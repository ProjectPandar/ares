//! Stored connector cut parity against the original `apply_connectors_in_model` /
//! `Cut::perform_with_plane` probe.

use ares_core::{
    ConfigOverrides, CutFrame, CutGrooveCut, CutPlacement, PlaterSession, ProjectVolumeType,
};
use serde_json::{Value, json};

use super::keep_paint_support::{PRISM, Probe, cut_entries, read, request};

fn connector(
    position: [f64; 3],
    radius: f32,
    height: f32,
    [kind, style, shape]: [&str; 3],
) -> Value {
    json!({
        "type": kind,
        "style": style,
        "shape": shape,
        "position": position,
        "radius": radius,
        "height": height,
        "radius_tolerance": 0.1,
        "height_tolerance": 0.2,
        "z_angle": 0.0,
    })
}

fn config_values(config: &impl serde::Serialize) -> std::collections::BTreeMap<String, String> {
    serde_json::to_value(config)
        .unwrap()
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, value)| !value.is_null())
        .map(|(key, value)| {
            (
                key.clone(),
                value
                    .as_str()
                    .map_or_else(|| value.to_string(), str::to_owned),
            )
        })
        .collect()
}

fn mesh_bytes(volume: &ares_core::ProjectVolume) -> Vec<u8> {
    let mesh = volume.mesh();
    let mut bytes = Vec::with_capacity(mesh.vertices().len() * 12 + mesh.triangles().len() * 12);
    for vertex in mesh.vertices() {
        bytes.extend(
            [vertex.x, vertex.y, vertex.z]
                .into_iter()
                .flat_map(|coordinate| (coordinate as f32).to_le_bytes()),
        );
    }
    for triangle in mesh.triangles() {
        bytes.extend(triangle.iter().flat_map(|index| index.to_le_bytes()));
    }
    bytes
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
            assert_eq!(
                mesh_bytes(ares_volume),
                mesh_bytes(native_volume),
                "{} mesh bytes",
                ares_volume.name()
            );
            assert_eq!(
                config_values(ares_volume.region_overrides()),
                config_values(native_volume.region_overrides()),
                "{} per-part settings",
                ares_volume.name()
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
    let cases: [(Value, CutFrame, bool); 4] = [
        (
            connector([0.0, 0.0, -1.0], 1.5, 3.0, ["plug", "prism", "circle"]),
            CutFrame {
                center: [135.5, 136.0, 5.0],
                rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
            false,
        ),
        (
            connector([1.0, 0.0, -1.0], 1.5, 2.5, ["dowel", "prism", "circle"]),
            CutFrame {
                center: [135.5, 136.0, 5.0],
                rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
            false,
        ),
        (
            connector([-1.0, 0.0, -1.0], 1.5, 2.5, ["snap", "prism", "circle"]),
            CutFrame {
                center: [135.5, 136.0, 5.0],
                rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
            false,
        ),
        (
            connector([0.0, 0.0, -1.0], 1.5, 3.0, ["plug", "frustum", "square"]),
            CutFrame {
                center: [135.5, 136.0, 5.0],
                rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
            true,
        ),
    ];
    for (connector, frame, keep_paint) in cases {
        let mut probe_request = request("plane", 5.0);
        probe_request["connectors"] = json!([connector.clone()]);
        probe_request["keep_paint"] = json!(keep_paint);
        probe_request["upper"]["place_on_cut"] = json!(true);
        probe_request["lower"]["place_on_cut"] = json!(false);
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
                "type": connector["type"],
                "style": connector["style"],
                "shape": connector["shape"],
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

fn connector_json(position: [f64; 3], radius: f32, height: f32, kind: &str) -> Value {
    json!({
        "type": kind,
        "style": "prism",
        "shape": "circle",
        "position": position,
        "radius": radius,
        "height": height,
        "radius_tolerance": 0.1,
        "height_tolerance": 0.2,
        "z_angle": 0.0,
    })
}

fn stored_cut(session: &mut PlaterSession, offset: [f64; 3], connectors: &[Value]) {
    let frame = CutFrame {
        center: [135.5, 136.0, 5.0],
        rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
    };
    session.cut_plane_open(0, 0).unwrap();
    session.cut_plane_set_center(frame.center).unwrap();
    for connector in connectors {
        let template: ares_core::CutConnector = serde_json::from_value(json!({
            "position": connector["position"],
            "rotation": frame.rotation,
            "radius": connector["radius"],
            "height": connector["height"],
            "radiusTolerance": connector["radius_tolerance"],
            "heightTolerance": connector["height_tolerance"],
            "zAngle": connector["z_angle"],
            "attributes": {
                "type": connector["type"],
                "style": connector["style"],
                "shape": connector["shape"],
            },
            "spaceProportion": 0.3,
            "bulgeProportion": 0.15,
        }))
        .unwrap();
        let world = [
            template.position[0] + offset[0],
            template.position[1] + offset[1],
            template.position[2] + offset[2],
        ];
        session.cut_connector_add_with(world, template).unwrap();
    }
    session
        .cut_with_stored_connectors((0, 0), frame, Default::default(), false)
        .unwrap();
}

#[test]
fn multi_part_and_copy_cuts_match_original_probe() {
    let probe = Probe::from_env().unwrap();

    // (a) Two solid parts + modifier + negative part, two plugs and one dowel.
    let multi = read("tests/parity/planar-cut/cut-multi-part-connectors.3mf");
    let connectors = [
        connector_json([-2.0, 0.0, -1.0], 1.5, 3.0, "plug"),
        connector_json([22.0, 0.0, -1.0], 1.5, 3.0, "plug"),
        connector_json([2.0, 0.0, -1.0], 1.0, 2.5, "dowel"),
    ];
    let mut probe_request = request("plane", 5.0);
    probe_request["connectors"] = json!(connectors);
    probe_request["upper"]["place_on_cut"] = json!(true);
    let (_, native) = probe.run(&multi, probe_request);
    let mut session = PlaterSession::load(multi).unwrap();
    stored_cut(&mut session, [135.5, 136.0, 6.0], &connectors);
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    compare_archives(&native, &saved);

    // (b) Same multi-part object with two copies, Dovetail.
    let groove_input = read("tests/parity/planar-cut/cut-multi-part-groove.3mf");
    let mut probe_request = request("groove", 5.0);
    probe_request["groove"] = json!({
        "inverse_zoom": 1.0,
        "depth": 1.5,
        "width": 4.0,
        "flaps_angle_degrees": 60.0,
        "angle_degrees": 0.0,
        "depth_tolerance": 0.1,
        "width_tolerance": 0.1,
        "count": 1,
        "gap": 10.0,
    });
    let (_, native) = probe.run(&groove_input, probe_request);
    let mut session = PlaterSession::load(groove_input).unwrap();
    session
        .cut_with_groove(
            (0, 0),
            CutFrame {
                center: [135.5, 136.0, 5.0],
                rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            },
            CutGrooveCut {
                groove: ares_core::CutGroove {
                    depth: 1.5,
                    width: 4.0,
                    flap_angle_degrees: 60.0,
                    groove_angle_degrees: 0.0,
                    depth_tolerance: 0.1,
                    width_tolerance: 0.1,
                    count: 1,
                    gap: 10.0,
                },
                keep: [true, true],
                placement: CutPlacement::default(),
            },
            false,
        )
        .unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    compare_archives(&native, &saved);

    // (c) One part, selected instance rotated and mirrored, two copies, connectors.
    let mirrored = read("tests/parity/planar-cut/cut-mirrored-copies.3mf");
    let connectors = [
        connector_json([-2.0, 0.0, -1.0], 1.5, 3.0, "plug"),
        connector_json([2.0, 0.0, -1.0], 1.0, 2.5, "dowel"),
    ];
    let mut probe_request = request("plane", 5.0);
    probe_request["connectors"] = json!(connectors);
    probe_request["upper"]["place_on_cut"] = json!(true);
    let (_, native) = probe.run(&mirrored, probe_request);
    let mut session = PlaterSession::load(mirrored).unwrap();
    stored_cut(&mut session, [135.5, 136.0, 6.0], &connectors);
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    compare_archives(&native, &saved);
}
