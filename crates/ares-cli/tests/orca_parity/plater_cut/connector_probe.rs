//! Stored connector cut parity against the original `apply_connectors_in_model` /
//! `Cut::perform_with_plane` probe.

use ares_core::{ConfigOverrides, CutFrame, PlaterSession, ProjectVolumeType};
use serde_json::{Value, json};

use super::keep_paint_support::{PRISM, Probe, cut_entries, read, request};

fn connector(position: [f64; 3], radius: f32, height: f32, [kind, style, shape]: [u8; 3]) -> Value {
    json!({
        "position": position,
        "radius": radius,
        "height": height,
        "radius_tolerance": 0.1,
        "height_tolerance": 0.2,
        "z_angle": 0.0,
        "attributes": { "type": kind, "style": style, "shape": shape },
    })
}

fn compare_archives(native_bytes: &[u8], ares_bytes: &[u8]) {
    let native = PlaterSession::load(native_bytes.to_vec()).unwrap();
    let ares = PlaterSession::load(ares_bytes.to_vec()).unwrap();
    let native_objects = native.project().objects();
    let ares_objects = ares.project().objects();
    assert_eq!(ares_objects.len(), native_objects.len(), "object count");
    for (ares_object, native_object) in ares_objects.iter().zip(native_objects) {
        assert_eq!(ares_object.name(), native_object.name());
        assert_eq!(
            ares_object.instances().len(),
            native_object.instances().len()
        );
        for (ares_instance, native_instance) in ares_object
            .instances()
            .iter()
            .zip(native_object.instances())
        {
            let ares_matrix = ares_instance.transform().to_column_major();
            let native_matrix = native_instance.transform().to_column_major();
            for (ares, native) in ares_matrix.iter().zip(native_matrix) {
                assert!(
                    (ares - native).abs() < 1e-6,
                    "instance transform {ares_matrix:?} vs {native_matrix:?}"
                );
            }
        }
        assert_eq!(ares_object.volumes().len(), native_object.volumes().len());
        for (ares_volume, native_volume) in
            ares_object.volumes().iter().zip(native_object.volumes())
        {
            assert_eq!(ares_volume.name(), native_volume.name());
            assert_eq!(ares_volume.volume_type(), native_volume.volume_type());
            assert_eq!(
                ares_volume.mesh().vertices().len(),
                native_volume.mesh().vertices().len()
            );
            assert_eq!(
                ares_volume.mesh().triangles().len(),
                native_volume.mesh().triangles().len()
            );
            let ares_matrix = ares_volume.transform().to_column_major();
            let native_matrix = native_volume.transform().to_column_major();
            for (ares, native) in ares_matrix.iter().zip(native_matrix) {
                assert!(
                    (ares - native).abs() < 1e-6,
                    "{} transform {ares_matrix:?} vs {native_matrix:?}",
                    ares_volume.name()
                );
            }
        }
    }
    let ares_entries = cut_entries(ares_bytes);
    let native_entries = cut_entries(native_bytes);
    assert_eq!(
        ares_entries.len(),
        native_entries.len(),
        "cut_information.xml"
    );
    for (ares_entry, native_entry) in ares_entries.iter().zip(&native_entries) {
        assert_ne!(ares_entry.0, 0);
        assert_ne!(native_entry.0, 0);
        assert_eq!(ares_entry.1, native_entry.1, "cut checksum");
        assert_eq!(ares_entry.2, native_entry.2, "connector count");
    }
}

#[test]
fn stored_connector_cut_matches_original_probe() {
    let probe = Probe::from_env().unwrap();
    let input = read(PRISM);
    let cases: [(&str, Value, CutFrame, bool); 4] = [
        (
            "plug-circle",
            connector([0.0, 0.0, -1.0], 1.5, 3.0, [0, 0, 3]),
            CutFrame {
                center: [135.5, 136.0, 5.0],
                rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
            false,
        ),
        (
            "dowel-circle",
            connector([1.0, 0.0, -1.0], 1.5, 2.5, [1, 0, 3]),
            CutFrame {
                center: [135.5, 136.0, 5.0],
                rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
            false,
        ),
        (
            "snap-circle",
            connector([-1.0, 0.0, -1.0], 1.5, 2.5, [2, 0, 3]),
            CutFrame {
                center: [135.5, 136.0, 5.0],
                rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
            false,
        ),
        (
            "plug-square-frustum-tilted",
            connector([0.0, 0.0, -1.0], 1.5, 3.0, [0, 1, 1]),
            CutFrame {
                center: [135.5, 136.0, 5.0],
                rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
            true,
        ),
    ];
    for (name, connector, frame, keep_paint) in cases {
        let mut probe_request = request("plane", 5.0);
        probe_request["name"] = json!(name);
        probe_request["connectors"] = json!([connector.clone()]);
        probe_request["keep_paint"] = json!(keep_paint);
        probe_request["place_on_cut_upper"] = json!(true);
        probe_request["place_on_cut_lower"] = json!(false);
        probe_request["flip_upper"] = json!(false);
        probe_request["flip_lower"] = json!(false);
        let (receipt, native) = probe.run(&input, probe_request);
        assert_eq!(receipt["ok"], true, "probe receipt {receipt}");
        let mut session = PlaterSession::load(input.clone()).unwrap();
        session.cut_plane_open(0, 0).unwrap();
        session.cut_plane_set_center(frame.center).unwrap();
        let template: ares_core::CutConnector = serde_json::from_value(json!({
            "position": connector["position"],
            "rotation": [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            "radius": connector["radius"],
            "height": connector["height"],
            "radiusTolerance": connector["radius_tolerance"],
            "heightTolerance": connector["height_tolerance"],
            "zAngle": connector["z_angle"],
            "attributes": {
                "type": match connector["attributes"]["type"].as_u64().unwrap() {
                    0 => "plug",
                    1 => "dowel",
                    _ => "snap",
                },
                "style": if connector["attributes"]["style"].as_u64().unwrap() == 0 { "prism" } else { "frustum" },
                "shape": match connector["attributes"]["shape"].as_u64().unwrap() {
                    0 => "triangle",
                    1 => "square",
                    2 => "hexagon",
                    _ => "circle",
                },
            },
            "spaceProportion": 0.3,
            "bulgeProportion": 0.15,
        }))
        .unwrap();
        // Template position is object-local in the fixture; add with the world point on the plane.
        let offset = {
            let point = session.project().objects()[0].instances()[0]
                .transform()
                .transform_point(ares_core::Point3d::new(0.0, 0.0, 0.0));
            [point.x, point.y, point.z]
        };
        let world = [
            template.position[0] + offset[0],
            template.position[1] + offset[1],
            template.position[2] + offset[2],
        ];
        session.cut_connector_add_with(world, template).unwrap();
        session
            .cut_with_stored_connectors((0, 0), frame, Default::default(), keep_paint)
            .unwrap();
        let saved = session.save_project(&ConfigOverrides::default()).unwrap();
        compare_archives(&native, &saved);
        let loaded = PlaterSession::load(saved).unwrap();
        assert!(
            loaded
                .project()
                .objects()
                .iter()
                .all(
                    |object| object.volumes().iter().all(|volume| volume.volume_type()
                        != ProjectVolumeType::NegativeVolume
                        || volume.name().starts_with("Connector-"))
                )
        );
    }
}
