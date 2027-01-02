//! Contour part selection and `Cut::perform_by_contour` (`GLGizmoCut.cpp:2109-2352`,
//! `CutUtils.cpp:450-545`) against the original probe.

use ares_core::{
    ConfigOverrides, CutConnector, CutFrame, CutPlacement, PlaterSession, paint_summary,
};
use serde_json::{Value, json};

use super::keep_paint_support::{Probe, painted, read};

const SPLIT_DISCONNECTED: &str = "tests/parity/planar-cut/split-disconnected.3mf";
const TWO_PARTS: &str = "tests/parity/saved-part-options/multipart.3mf";

fn contour_request(
    center: [f64; 3],
    selected: &[bool],
    connectors: Option<Value>,
    keep_paint: bool,
) -> Value {
    let mut request = json!({
        "operation": "contour",
        "plane": { "center": center, "rotation_degrees": [0.0, 0.0, 0.0] },
        "upper": { "keep": true, "place_on_cut": false, "flip": false },
        "lower": { "keep": true, "place_on_cut": false, "flip": false },
        "to_parts": false,
        "keep_paint": keep_paint,
        "snap": { "space": 0.3, "bulge": 0.15 },
        "selected": selected,
    });
    if let Some(connectors) = connectors {
        request["connectors"] = connectors;
    }
    request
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
                    (ares - native).abs() < 1e-5,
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
                    (ares - native).abs() < 1e-5,
                    "{} transform {ares_matrix:?} vs {native_matrix:?}",
                    ares_volume.name()
                );
            }
        }
    }
}

fn cut_by_contour(
    input: &[u8],
    center: [f64; 3],
    selected: &[bool],
    connectors: Option<Value>,
    keep_paint: bool,
) -> (Value, Vec<u8>) {
    let probe = Probe::from_env().unwrap();
    let request = contour_request(center, selected, connectors.clone(), keep_paint);
    let (receipt, native) = probe.run(input, request);
    let mut session = PlaterSession::load(input.to_vec()).unwrap();
    if connectors.is_some() {
        session.cut_plane_open(0, 0).unwrap();
        session.cut_plane_set_center(center).unwrap();
    }
    if let Some(connectors) = connectors {
        for connector in connectors.as_array().unwrap() {
            let template: CutConnector = serde_json::from_value(json!({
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
            let offset = session.project().objects()[0].instances()[0]
                .transform()
                .transform_point(ares_core::Point3d::new(0.0, 0.0, 0.0));
            let position = template.position;
            session
                .cut_connector_add_with(
                    [
                        position[0] + offset.x,
                        position[1] + offset.y,
                        position[2] + offset.z,
                    ],
                    template,
                )
                .unwrap();
        }
    }
    session
        .cut_by_contour(
            (0, 0),
            ares_core::CutContourOptions {
                frame: CutFrame {
                    center,
                    rotation: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                },
                selected,
                placement: CutPlacement::default(),
                keep: [true, true],
                keep_paint,
            },
        )
        .unwrap();
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    compare_archives(&native, &saved);
    (receipt, saved)
}

#[test]
fn contour_two_islands_one_switched_matches_original() {
    let input = read(SPLIT_DISCONNECTED);
    let (receipt, _) = cut_by_contour(
        &input,
        [135.5, 136.0, -7.0],
        &[true, false, true],
        None,
        false,
    );
    assert_eq!(receipt["ok"], true, "probe receipt {receipt}");
}

#[test]
fn contour_connector_on_switched_island_matches_original() {
    let input = read(SPLIT_DISCONNECTED);
    let connectors = json!([{
        "type": "plug", "style": "prism", "shape": "circle",
        "position": [20.0, 0.0, 0.0], "radius": 1.5, "height": 3.0,
        "radius_tolerance": 0.1, "height_tolerance": 0.2, "z_angle": 0.0,
    }]);
    let (receipt, _) = cut_by_contour(
        &input,
        [135.5, 136.0, 6.0],
        &[true, false, true, false, true, false],
        Some(connectors),
        false,
    );
    assert_eq!(receipt["ok"], true, "probe receipt {receipt}");
}

#[test]
fn contour_object_with_two_parts_matches_original() {
    let input = read(TWO_PARTS);
    let (receipt, _) = cut_by_contour(&input, [110.0, 110.0, -1.0], &[true, false], None, false);
    assert_eq!(receipt["ok"], true, "probe receipt {receipt}");
}

#[test]
fn contour_keeps_paint_on_switched_islands_matches_original() {
    let input = painted(&read(SPLIT_DISCONNECTED));
    let (receipt, saved) = cut_by_contour(
        &input,
        [135.5, 136.0, -7.0],
        &[true, false, true],
        None,
        true,
    );
    assert_eq!(receipt["ok"], true, "probe receipt {receipt}");
    let probe = Probe::from_env().unwrap();
    let (_, native) = probe.run(
        &input,
        contour_request([135.5, 136.0, -7.0], &[true, false, true], None, true),
    );
    let native = PlaterSession::load(native).unwrap();
    let ares = PlaterSession::load(saved).unwrap();
    assert_eq!(
        paint_summary(ares.project(), &[]).unwrap(),
        paint_summary(native.project(), &[]).unwrap()
    );
}

#[test]
fn contour_distributes_modifiers_to_touched_halves_matches_original() {
    let input = read("tests/parity/planar-cut/clone-multivolume.3mf");
    let (receipt, _) = cut_by_contour(
        &input,
        [80.0, 50.0, 5.0],
        &[true, false, true, false, true, false, true, false, false],
        None,
        false,
    );
    assert_eq!(receipt["ok"], true, "probe receipt {receipt}");
}

#[test]
fn contour_asymmetric_island_keeps_object_origin_matches_original() {
    let input = read(SPLIT_DISCONNECTED);
    let (receipt, _) = cut_by_contour(
        &input,
        [135.5, 136.0, -7.0],
        &[true, false, false],
        None,
        false,
    );
    assert_eq!(receipt["ok"], true, "probe receipt {receipt}");
}

#[test]
fn contour_one_sided_selection_with_modifiers_matches_original() {
    let input = read("tests/parity/planar-cut/clone-multivolume.3mf");
    let (receipt, _) = cut_by_contour(&input, [80.0, 50.0, 5.0], &[true; 9], None, false);
    assert_eq!(receipt["ok"], true, "probe receipt {receipt}");
}

#[test]
fn contour_asymmetric_island_with_rotated_instance_matches_original() {
    let original = PlaterSession::load(read(SPLIT_DISCONNECTED)).unwrap();
    let bytes = original.save_project(&ConfigOverrides::default()).unwrap();
    let mut rotated = PlaterSession::load(bytes).unwrap();
    rotated.set_absolute_rotation(0, 0, 2, 30.0).unwrap();
    let input = rotated.save_project(&ConfigOverrides::default()).unwrap();
    let (receipt, _) = cut_by_contour(
        &input,
        [135.5, 136.0, -7.0],
        &[true, false, false],
        None,
        false,
    );
    assert_eq!(receipt["ok"], true, "probe receipt {receipt}");
}
