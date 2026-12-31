//! Cut plane frame (`GLGizmoCut3D::update_bb`, `set_center_pos`, `reset_cut_plane`,
//! `GLGizmoCut.cpp:1900-2030,2567-2578,3537-3578`).

use std::path::PathBuf;
use std::process::Command;

use ares_core::{ConfigOverrides, CutFrame, PlaterSession, ProjectVolumeType};
use serde_json::{Value, json};

use crate::native_environment;
use crate::runner::repo_root;

const PRISM: &str = "tests/parity/planar-cut/cut-prism.3mf";

fn prism() -> Vec<u8> {
    std::fs::read(repo_root().join(PRISM)).unwrap()
}

fn bounds(input: &[u8]) -> ([f64; 3], [f64; 3]) {
    let session = PlaterSession::load(input.to_vec()).unwrap();
    let item = &session.project().objects()[0];
    let instance = item.instances()[0].transform();
    let mut minimum = [f64::INFINITY; 3];
    let mut maximum = [f64::NEG_INFINITY; 3];
    for volume in item.volumes() {
        if volume.volume_type() == ProjectVolumeType::ParameterModifier {
            continue;
        }
        let transform = instance.then(volume.transform());
        for vertex in volume.mesh().vertices() {
            include(
                &mut minimum,
                &mut maximum,
                transform.transform_point(*vertex),
            );
        }
    }
    (minimum, maximum)
}

fn include(minimum: &mut [f64; 3], maximum: &mut [f64; 3], point: ares_core::Point3d) {
    for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
        minimum[axis] = minimum[axis].min(value);
        maximum[axis] = maximum[axis].max(value);
    }
}

fn geometry(archive: &[u8]) -> Vec<(usize, usize, [f64; 3], [f64; 3])> {
    let session = PlaterSession::load(archive.to_vec()).unwrap();
    session
        .project()
        .objects()
        .iter()
        .flat_map(|object| {
            let instance = object.instances()[0].transform();
            object.volumes().iter().map(move |volume| {
                let transform = instance.then(volume.transform());
                let mut minimum = [f64::INFINITY; 3];
                let mut maximum = [f64::NEG_INFINITY; 3];
                for vertex in volume.mesh().vertices() {
                    include(
                        &mut minimum,
                        &mut maximum,
                        transform.transform_point(*vertex),
                    );
                }
                (
                    volume.mesh().vertices().len(),
                    volume.mesh().triangles().len(),
                    minimum,
                    maximum,
                )
            })
        })
        .collect()
}

#[test]
fn cut_plane_state_initializes_and_accepts_center_edits_like_original() {
    let input = prism();
    let (minimum, maximum) = bounds(&input);
    let expected_center = std::array::from_fn(|axis| (minimum[axis] + maximum[axis]) * 0.5);
    let size: [f64; 3] = std::array::from_fn(|axis| maximum[axis] - minimum[axis]);
    let radius = 0.5 * (size[0] * size[0] + size[1] * size[1] + size[2] * size[2]).sqrt();

    let mut session = PlaterSession::load(input).unwrap();
    assert!(session.cut_plane_state().is_none());
    let state = session.cut_plane_open(0, 0).unwrap();
    assert_eq!(state.center, expected_center);
    assert_eq!(state.initial_center, expected_center);
    assert_eq!(state.bounds_min, minimum);
    assert_eq!(state.bounds_max, maximum);
    assert_eq!(state.radius, radius);
    assert_eq!(state.plane_radius, 1.5 * radius);
    assert_eq!(
        state.rotation,
        [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]
    );
    assert_eq!(state.rotation_degrees, [0.0, 0.0, 0.0]);

    let mut moved = expected_center;
    moved[0] += 2.0;
    moved[2] += 1.0;
    let state = session.cut_plane_set_center(moved).unwrap();
    assert_eq!(state.center, moved);

    let mut outside = moved;
    outside[2] = maximum[2] + 20.0;
    let state = session.cut_plane_set_center(outside).unwrap();
    assert_eq!(
        state.center, moved,
        "far center without crossing must be rejected"
    );

    let rotated = session.cut_plane_set_rotation([30.0, 0.0, 0.0]).unwrap();
    assert!((rotated.rotation_degrees[0] - 30.0).abs() < 1e-12);
    assert_eq!(rotated.center, moved);
    let state = session.cut_plane_reset().unwrap();
    assert_eq!(state.center, expected_center);
    assert_eq!(
        state.rotation,
        [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]
    );
    session.cut_plane_close();
    assert!(session.cut_plane_state().is_none());
}

struct Probe {
    binary: PathBuf,
    resources: PathBuf,
}

impl Probe {
    fn from_env() -> Self {
        let binary = native_environment::binary("ARES_ORCA_CUT_PLANE_BIN").unwrap();
        let package = binary.ancestors().nth(2).unwrap();
        let resources = package.join("share/cut-plane/resources");
        assert!(
            resources.is_dir(),
            "missing cut-plane resources {resources:?}"
        );
        Self { binary, resources }
    }

    fn run(&self, input: &[u8], request: Value) -> (Value, Vec<u8>) {
        let root = tempfile::Builder::new()
            .prefix("cut-plane-probe-")
            .tempdir()
            .unwrap();
        let input_path = root.path().join("input.3mf");
        let request_path = root.path().join("request.json");
        let output_path = root.path().join("output.3mf");
        let receipt_path = root.path().join("receipt.json");
        let data = root.path().join("data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(&input_path, input).unwrap();
        std::fs::write(&request_path, serde_json::to_vec(&request).unwrap()).unwrap();
        let output = Command::new(&self.binary)
            .arg(&request_path)
            .arg(&input_path)
            .arg(&self.resources)
            .arg(&data)
            .arg(&output_path)
            .arg(&receipt_path)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "cut probe failed: {:?}\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
        let receipt = serde_json::from_slice(&std::fs::read(&receipt_path).unwrap()).unwrap();
        (receipt, std::fs::read(&output_path).unwrap())
    }
}

#[test]
fn cut_plane_rotation_and_frame_cut_matches_probe() {
    let probe = Probe::from_env();
    let input = prism();
    let (minimum, maximum) = bounds(&input);
    let center = std::array::from_fn(|axis| (minimum[axis] + maximum[axis]) * 0.5);
    let request = json!({
        "operation": "plane",
        "plane": {
            "center": [135.5, 136.0, center[2]],
            "rotation_degrees": [30.0, 0.0, 0.0],
        },
        "upper": { "keep": true, "place_on_cut": true, "flip": false },
        "lower": { "keep": true, "place_on_cut": false, "flip": false },
        "to_parts": false,
        "keep_paint": true,
        "snap": { "space": 0.3, "bulge": 0.15 },
    });
    let (receipt, native) = probe.run(&input, request);
    let normal = receipt["plane_normal"].as_array().unwrap();
    let expected_normal: [f64; 3] = std::array::from_fn(|axis| normal[axis].as_f64().unwrap());

    let mut session = PlaterSession::load(input).unwrap();
    session.cut_plane_open(0, 0).unwrap();
    session.cut_plane_set_rotation([30.0, 0.0, 0.0]).unwrap();
    let state = session.cut_plane_set_center(center).unwrap();
    let rotation = state.rotation;
    let actual_normal = [rotation[6], rotation[7], rotation[8]];
    for axis in 0..3 {
        assert!(
            (actual_normal[axis] - expected_normal[axis]).abs() < 1e-12,
            "rotation normal {actual_normal:?} != probe {expected_normal:?}"
        );
    }
    let frame = CutFrame {
        center: state.center,
        rotation: state.rotation,
    };
    session
        .cut_with_frame(
            (0, 0),
            frame,
            ares_core::CutSeparate {
                keep: [true, true],
                placement: Default::default(),
                keep_paint: false,
            },
        )
        .unwrap();
    assert!(session.cut_plane_state().is_none(), "cut clears the frame");
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let native_geometry = geometry(&native);
    let ares_geometry = geometry(&saved);
    assert_eq!(ares_geometry.len(), native_geometry.len());
    for (native, ares) in native_geometry.iter().zip(&ares_geometry) {
        assert_eq!(ares.0, native.0, "vertex count");
        assert_eq!(ares.1, native.1, "triangle count");
        for axis in 0..3 {
            assert!(
                (ares.2[axis] - native.2[axis]).abs() < 1e-5,
                "min {ares:?} vs {native:?}"
            );
            assert!(
                (ares.3[axis] - native.3[axis]).abs() < 1e-5,
                "max {ares:?} vs {native:?}"
            );
        }
    }
}
