//! Auto-generation parity against the extracted `GLGizmoBrimEars::auto_generate`.

use std::path::Path;
use std::process::Command;

use ares_core::ProjectVolumeType;
use ares_core::brim_ears::{
    BrimEarsAutoGenerate, BrimEarsVolume, BrimPoint, auto_generate, first_layer,
};
use serde_json::{Value, json};

use super::random::scene;
use super::{Rng, Scene, probe_path, scene_json};

fn config(index: usize) -> (f32, f32, f32) {
    let radii = [0.1_f32, 1.0, 3.36, 7.5, 100.0];
    let angles = [1.0_f32, 30.0, 90.0, 125.0, 180.0];
    let detection = [0.0_f32, 0.01, 0.5, 1.0, 2.5, 100.0];
    (
        radii[index % radii.len()],
        angles[(index / 2) % angles.len()],
        detection[(index / 3) % detection.len()],
    )
}

fn run_probe(probe: &Path, scenes: &[Scene]) -> Value {
    let directory = tempfile::Builder::new()
        .prefix("brim-ears-auto-")
        .tempdir()
        .unwrap();
    let input = directory.path().join("input.json");
    let output = directory.path().join("output.json");
    let scenes = scenes
        .iter()
        .enumerate()
        .map(|(index, scene)| {
            let (radius, angle, detection) = config(index);
            let mut value = scene_json(scene);
            value["auto_generate"] = json!({
                "new_point_head_radius": radius,
                "max_angle": angle,
                "detection_radius": detection,
                "repeat": index % 3 == 0,
            });
            value
        })
        .collect::<Vec<_>>();
    std::fs::write(
        &input,
        serde_json::to_vec(&json!({ "scenes": scenes })).unwrap(),
    )
    .unwrap();
    let status = Command::new(probe)
        .arg(&input)
        .arg(&output)
        .status()
        .unwrap_or_else(|error| panic!("run brim-ears probe {probe:?}: {error}"));
    assert!(status.success(), "brim-ears probe failed: {status:?}");
    serde_json::from_slice(&std::fs::read(&output).unwrap()).unwrap()
}

fn assert_f32(actual: f32, expected: &Value, context: &str) {
    let expected = expected.as_f64().unwrap() as f32;
    assert_eq!(
        actual.to_bits(),
        expected.to_bits(),
        "{context}: {actual} != {expected}"
    );
}

fn assert_entry(
    entry: &ares_core::brim_ears::BrimEarEntry,
    expected: &Value,
    context: &str,
    normal: bool,
) {
    let position = expected["position"].as_array().unwrap();
    for (axis, value) in position.iter().enumerate() {
        assert_f32(
            entry.point.position[axis],
            value,
            &format!("{context} position[{axis}]"),
        );
    }
    assert_f32(
        entry.point.head_front_radius,
        &expected["radius"],
        &format!("{context} radius"),
    );
    assert_eq!(entry.selected, expected["selected"].as_bool().unwrap());
    if normal {
        let values = expected["normal"].as_array().unwrap();
        for (axis, value) in values.iter().enumerate() {
            assert_f32(
                entry.normal[axis],
                value,
                &format!("{context} normal[{axis}]"),
            );
        }
    }
}

fn assert_result(
    entries: &[ares_core::brim_ears::BrimEarEntry],
    expected: &Value,
    context: &str,
    normal: bool,
    points: usize,
) {
    let expected_entries = expected["entries"].as_array().unwrap();
    assert_eq!(
        entries.len(),
        expected_entries.len(),
        "{context} entry count"
    );
    for (index, (entry, value)) in entries.iter().zip(expected_entries).enumerate() {
        assert_entry(entry, value, &format!("{context} entry {index}"), normal);
    }
    let errors = entries
        .iter()
        .map(|entry| entry.is_error)
        .collect::<Vec<_>>();
    assert_eq!(json!(errors), expected["errors"], "{context} errors");
    assert_eq!(
        expected["snapshots"].as_u64().unwrap() as usize,
        points,
        "{context} snapshots"
    );
}

#[test]
fn brim_ears_auto_generate_matches_original_probe() {
    let Some(probe) = probe_path() else {
        return;
    };
    let mut rng = Rng::new(0x6670_1228);
    let scenes: Vec<_> = (0..180).map(|index| scene(&mut rng, index)).collect();
    let receipt = run_probe(&probe, &scenes);
    let package = probe.ancestors().nth(2).unwrap();
    let source_pin =
        std::fs::read_to_string(package.join("share/brim-ears-probe/source-pin")).unwrap();
    assert_eq!(receipt["source_pin"], source_pin.trim());
    let results = receipt["scenes"].as_array().unwrap();
    assert_eq!(results.len(), scenes.len());
    for (index, (scene, original)) in scenes.iter().zip(results).enumerate() {
        let context = format!("scene {index} {}", scene.category);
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
        let layer = first_layer(&volumes).unwrap();
        let (radius, angle, detection) = config(index);
        let settings = BrimEarsAutoGenerate {
            new_point_head_radius: radius,
            max_angle: angle,
            detection_radius: detection,
        };
        let entries = auto_generate(&scene.points, &layer, scene.instance, settings).unwrap();
        assert_result(
            &entries,
            &original["auto_generate"],
            &context,
            true,
            layer.len(),
        );
        for (point, entry) in scene.points.iter().zip(&entries) {
            assert_eq!(entry.point, *point, "{context}: existing point changed");
        }
        if index % 3 == 0 {
            let points: Vec<BrimPoint> = entries.iter().map(|entry| entry.point).collect();
            let repeated = auto_generate(&points, &layer, scene.instance, settings).unwrap();
            assert_eq!(repeated.len(), entries.len(), "{context}: duplicate added");
            assert_result(
                &repeated,
                &original["auto_generate_repeat"],
                &format!("{context} repeat"),
                false,
                2 * layer.len(),
            );
        }
    }
}
