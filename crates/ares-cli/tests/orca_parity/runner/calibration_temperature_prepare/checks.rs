use ares_core::{
    PlaterSession, Point3d, ProjectObject, ProjectVolume, ProjectVolumeType, Transform3d,
};
use serde_json::{Value, json};

pub(crate) fn close(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

fn vector3_transform(transform: ares_core::Transform3d) -> [f64; 3] {
    let m = transform.to_column_major();
    [m[12], m[13], m[14]]
}

struct MeshStats {
    min: [f64; 3],
    max: [f64; 3],
    area: f64,
    volume: f64,
    triangles: usize,
    vertices: usize,
}

impl MeshStats {
    fn new() -> Self {
        Self {
            min: [f64::INFINITY; 3],
            max: [f64::NEG_INFINITY; 3],
            area: 0.0,
            volume: 0.0,
            triangles: 0,
            vertices: 0,
        }
    }

    fn add_point(&mut self, point: Point3d) {
        for (axis, value) in [point.x, point.y, point.z].into_iter().enumerate() {
            self.min[axis] = self.min[axis].min(value);
            self.max[axis] = self.max[axis].max(value);
        }
    }

    fn add_part(&mut self, instance: Transform3d, part: &ProjectVolume) {
        let matrix = part.transform();
        let world: Vec<_> = part
            .mesh()
            .vertices()
            .iter()
            .map(|&point| instance.transform_point(matrix.transform_point(point)))
            .collect();
        for &point in &world {
            self.add_point(point);
        }
        self.vertices += world.len();
        for tri in part.mesh().triangles() {
            let a = world[tri[0] as usize];
            let b = world[tri[1] as usize];
            let c = world[tri[2] as usize];
            let ab = [b.x - a.x, b.y - a.y, b.z - a.z];
            let ac = [c.x - a.x, c.y - a.y, c.z - a.z];
            let cross = [
                ab[1] * ac[2] - ab[2] * ac[1],
                ab[2] * ac[0] - ab[0] * ac[2],
                ab[0] * ac[1] - ab[1] * ac[0],
            ];
            self.area +=
                0.5 * (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
            let bc = [
                b.y * c.z - b.z * c.y,
                b.z * c.x - b.x * c.z,
                b.x * c.y - b.y * c.x,
            ];
            self.volume += (a.x * bc[0] + a.y * bc[1] + a.z * bc[2]) / 6.0;
            self.triangles += 1;
        }
    }

    fn add_object(&mut self, object: &ProjectObject) {
        let Some(instance) = object.instances().first() else {
            return;
        };
        let instance = instance.transform();
        for part in object.volumes() {
            if part.volume_type() == ProjectVolumeType::ModelPart {
                self.add_part(instance, part);
            }
        }
    }
}

fn geometry(session: &PlaterSession) -> Vec<Value> {
    let project = session.project();
    project
        .objects()
        .iter()
        .map(|object| {
            let mut entry = json!({"name": object.name(), "instances": object.instances().len()});
            if let Some(instance) = object.instances().first() {
                let transform = instance.transform();
                entry["offset"] = json!(vector3_transform(transform));
                let m = transform.to_column_major();
                entry["scaling"] = json!([m[0], m[5], m[10]]);
            }
            let stats = {
                let mut stats = MeshStats::new();
                stats.add_object(object);
                stats
            };
            entry["bbox"] = json!([
                stats.min[0],
                stats.min[1],
                stats.min[2],
                stats.max[0],
                stats.max[1],
                stats.max[2]
            ]);
            entry["triangles"] = json!(stats.triangles);
            entry["vertices"] = json!(stats.vertices);
            entry["area"] = json!(stats.area);
            entry["volume"] = json!(stats.volume.abs());
            entry
        })
        .collect()
}

pub(crate) fn compare_geometry(session: &PlaterSession, expected: &Value, label: &str) {
    let actual = geometry(session);
    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len(), "{label}: object count");
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        assert_eq!(
            actual["name"], expected["name"],
            "{label}: object {index} name"
        );
        assert_eq!(
            actual["instances"], expected["instances"],
            "{label}: object {index} instances"
        );
        let actual_bbox = actual["bbox"].as_array().unwrap();
        let expected_bbox = expected["bbox"].as_array().unwrap();
        for axis in 0..6 {
            assert!(
                close(
                    actual_bbox[axis].as_f64().unwrap(),
                    expected_bbox[axis].as_f64().unwrap(),
                    5e-3,
                ),
                "{label}: object {index} bbox[{axis}]: {} vs {}",
                actual_bbox[axis],
                expected_bbox[axis]
            );
        }
        assert_eq!(
            actual["triangles"], expected["triangles"],
            "{label}: triangles"
        );
        assert_eq!(
            actual["vertices"], expected["vertices"],
            "{label}: vertices"
        );
        let expected_area = expected["area"].as_f64().unwrap();
        let actual_area = actual["area"].as_f64().unwrap();
        assert!(
            close(actual_area, expected_area, expected_area * 1e-4 + 1e-3),
            "{label}: area {actual_area} vs {expected_area}"
        );
        let expected_volume = expected["volume"].as_f64().unwrap();
        let actual_volume = actual["volume"].as_f64().unwrap();
        assert!(
            close(
                actual_volume,
                expected_volume,
                expected_volume * 1e-4 + 1e-3
            ),
            "{label}: volume {actual_volume} vs {expected_volume}"
        );
    }
}

pub(crate) fn check_object_config(session: &PlaterSession, expected: &Value, label: &str) {
    let actual = session.project().object_options(0);
    for (key, value) in expected.as_object().unwrap() {
        let token = value.as_str().unwrap();
        assert_eq!(
            actual.get(key).map(String::as_str),
            Some(token),
            "{label}: object option {key}"
        );
    }
    if !expected.as_object().unwrap().contains_key("layer_height") {
        assert!(
            !actual.contains_key("layer_height"),
            "{label}: layer_height override must stay absent"
        );
    }
}

pub(crate) fn check_settings(
    session: &PlaterSession,
    edits: &ares_core::CalibrationPresetEdits,
    expected: &Value,
    label: &str,
) {
    let token = |kind: &str, key: &str| {
        let edit = match kind {
            "printer" => edits.printer.as_ref(),
            "process" => edits.process.as_ref(),
            _ => edits.filament.as_ref(),
        };
        edit.and_then(|edit| edit.values.get(key))
    };
    let bool_token = |value: &Value| {
        value
            .as_str()
            .is_some_and(|token| token == "1" || token == "true")
    };
    let resonance = token("printer", "resonance_avoidance")
        .map(bool_token)
        .unwrap_or(
            session
                .project()
                .settings()
                .printer
                .machine
                .resonance_avoidance
                .0,
        );
    assert_eq!(
        resonance,
        expected["resonance_avoidance"].as_bool().unwrap(),
        "{label}: resonance_avoidance"
    );
    let wrapping = token("process", "enable_wrapping_detection")
        .map(bool_token)
        .unwrap_or(
            session
                .project()
                .settings()
                .process
                .gcode
                .enable_wrapping_detection
                .0,
        );
    assert_eq!(
        wrapping,
        expected["enable_wrapping_detection"].as_bool().unwrap(),
        "{label}: enable_wrapping_detection"
    );
    for key in ["nozzle_temperature_initial_layer", "nozzle_temperature"] {
        let actual: Vec<i64> = match token("filament", key) {
            Some(Value::Array(values)) => values
                .iter()
                .map(|value| value.as_str().unwrap().parse().unwrap())
                .collect(),
            Some(Value::String(value)) => value
                .split(',')
                .map(|value| value.parse().unwrap())
                .collect(),
            _ => {
                let values = match key {
                    "nozzle_temperature_initial_layer" => {
                        &session
                            .project()
                            .settings()
                            .filament
                            .print
                            .nozzle_temperature_initial_layer
                    }
                    _ => {
                        &session
                            .project()
                            .settings()
                            .filament
                            .print
                            .nozzle_temperature
                    }
                };
                values.0.iter().map(|value| i64::from(value.0)).collect()
            }
        };
        let expected: Vec<i64> = expected[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_i64().unwrap())
            .collect();
        assert_eq!(actual, expected, "{label}: {key}");
    }
    let height = token("process", "initial_layer_print_height")
        .and_then(Value::as_str)
        .map(|token| token.parse::<f64>().unwrap())
        .unwrap_or(
            session
                .project()
                .settings()
                .process
                .print
                .initial_layer_print_height
                .0,
        );
    let expected_height = expected["initial_layer_print_height"].as_f64().unwrap();
    assert!(
        close(height, expected_height, 1e-9),
        "{label}: initial_layer_print_height"
    );
}
