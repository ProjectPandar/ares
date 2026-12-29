//! Connector checks (`GLGizmoCut.cpp:3240-3360`) and applying stored connectors
//! (`GLGizmoCut.cpp:3505-3535`).

use std::io::{Cursor, Read};

use super::cut_support::plug_template;
use crate::runner::repo_root;
use ares_core::{ConfigOverrides, CutFrame, PlaterSession, ProjectVolumeType};

const PRISM: &str = "tests/parity/planar-cut/cut-prism.3mf";

fn prism() -> Vec<u8> {
    std::fs::read(repo_root().join(PRISM)).unwrap()
}

fn open() -> (PlaterSession, ares_core::CutPlaneState) {
    let mut session = PlaterSession::load(prism()).unwrap();
    let state = session.cut_plane_open(0, 0).unwrap();
    (session, state)
}

fn cut_entries(archive: &[u8]) -> Vec<(u64, u64, u64)> {
    let mut zip = zip::ZipArchive::new(Cursor::new(archive)).unwrap();
    let Ok(mut file) = zip.by_name("Metadata/cut_information.xml") else {
        return Vec::new();
    };
    let mut text = String::new();
    file.read_to_string(&mut text).unwrap();
    let mut entries = Vec::new();
    for fragment in text.split("<cut_id ").skip(1) {
        let parse = |key: &str| -> u64 {
            let start = fragment.find(&format!("{key}=\"")).unwrap() + key.len() + 2;
            fragment[start..start + fragment[start..].find('"').unwrap()]
                .parse()
                .unwrap()
        };
        entries.push((parse("id"), parse("check_sum"), parse("connectors_cnt")));
    }
    entries
}

#[test]
fn connector_validation_reports_contour_object_and_overlap() {
    let (mut session, state) = open();
    let center = state.center;
    let connector = session
        .cut_connector_add_with(center, plug_template())
        .unwrap();
    let validation = session.cut_connector_validation().unwrap();
    assert!(validation.valid_contour);
    assert!(validation.invalid.is_empty(), "{validation:?}");
    assert_eq!(
        (
            validation.outside_contour,
            validation.outside_object,
            validation.overlap
        ),
        (0, 0, false)
    );

    session
        .cut_connector_add_with([center[0] + 2.0, center[1], center[2]], plug_template())
        .unwrap();
    let validation = session.cut_connector_validation().unwrap();
    assert_eq!(validation.invalid, vec![0, 1]);
    assert!(validation.overlap);
    assert_eq!(validation.outside_contour, 0);
    assert_eq!(validation.outside_object, 0);

    let mut tall = connector.clone();
    tall.position[0] = 3.5;
    tall.height = 7.0;
    session.cut_connectors_replace(vec![tall]).unwrap();
    let validation = session.cut_connector_validation().unwrap();
    assert_eq!(validation.invalid, vec![0]);
    assert_eq!(validation.outside_object, 1);
    assert_eq!(validation.outside_contour, 0);

    let mut edge = connector.clone();
    edge.position[0] = 4.5;
    session.cut_connectors_replace(vec![edge]).unwrap();
    let validation = session.cut_connector_validation().unwrap();
    assert_eq!(validation.invalid, vec![0]);
    assert_eq!(validation.outside_contour, 1);
    assert_eq!(validation.outside_object, 0);

    assert!(
        session
            .cut_connector_add_with([center[0] + 6.0, center[1], center[2]], plug_template())
            .is_err()
    );
    assert_eq!(session.cut_plane_connectors().unwrap().len(), 1);
    assert!(
        session
            .cut_connector_move(0, [center[0] + 6.0, center[1], center[2]])
            .is_err()
    );
}

#[test]
fn stored_connectors_cut_builds_tools_and_cut_information() {
    for keep_paint in [false, true] {
        let (mut session, state) = open();
        session
            .cut_connector_add_with(state.center, plug_template())
            .unwrap();
        let frame = CutFrame {
            center: state.center,
            rotation: state.rotation,
        };
        session
            .cut_with_stored_connectors((0, 0), frame, Default::default(), keep_paint)
            .unwrap();
        let objects = session.project().objects();
        assert_eq!(objects.len(), 2);
        for object in objects {
            assert_eq!(object.instances().len(), 1);
            assert_eq!(object.volumes().len(), 2);
            assert_eq!(
                object.volumes()[0].volume_type(),
                ProjectVolumeType::ModelPart
            );
            assert_eq!(object.volumes()[1].name(), "Connector-1");
        }
        assert_eq!(
            objects[0].volumes()[1].volume_type(),
            ProjectVolumeType::NegativeVolume
        );
        assert_eq!(
            objects[1].volumes()[1].volume_type(),
            ProjectVolumeType::ModelPart
        );
        assert!(session.cut_plane_state().is_none());
        let saved = session.save_project(&ConfigOverrides::default()).unwrap();
        let entries = cut_entries(&saved);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0], entries[1]);
        assert_eq!(entries[0].2, 1);
        assert_ne!(entries[0].0, 0);
        assert_eq!(entries[0].1, 2);
    }
}

#[test]
fn stored_connectors_refuse_invalid_connectors() {
    let (mut session, state) = open();
    let connector = session
        .cut_connector_add_with(state.center, plug_template())
        .unwrap();
    let mut edge = connector;
    edge.position[0] = 4.5;
    session.cut_connectors_replace(vec![edge]).unwrap();
    let frame = CutFrame {
        center: state.center,
        rotation: state.rotation,
    };
    assert!(
        session
            .cut_with_stored_connectors((0, 0), frame, Default::default(), false)
            .is_err()
    );
    assert_eq!(session.project().objects().len(), 1);
    assert!(session.cut_plane_state().is_some());
}

#[test]
fn connector_contour_checks_each_volume() {
    let input =
        std::fs::read(repo_root().join("tests/parity/planar-cut/clone-multivolume.3mf")).unwrap();
    let model = super::rewrite_archive(&input, |name, text| {
        (name == "3D/3dmodel.model").then(|| {
            text.replacen(
                "transform=\"1 0 0 0 1 0 0 0 1 10 0 0\"",
                "transform=\"1 0 0 0 1 0 0 0 1 5 0 0\"",
                1,
            )
        })
    });
    let mut session = PlaterSession::load(model).unwrap();
    let state = session.cut_plane_open(0, 0).unwrap();
    session
        .cut_connector_add_with(state.center, plug_template())
        .unwrap();
    let validation = session.cut_connector_validation().unwrap();
    assert_eq!(validation.outside_contour, 0, "{validation:?}");
    assert_eq!(validation.outside_object, 0, "{validation:?}");
}

#[test]
fn connector_mesh_box_uses_real_shape_and_style_extents() {
    let shapes = [
        ares_core::CutConnectorShape::Triangle,
        ares_core::CutConnectorShape::Square,
        ares_core::CutConnectorShape::Hexagon,
        ares_core::CutConnectorShape::Circle,
    ];
    let cases: Vec<(ares_core::CutConnectorType, ares_core::CutConnectorStyle)> = vec![
        (
            ares_core::CutConnectorType::Plug,
            ares_core::CutConnectorStyle::Prism,
        ),
        (
            ares_core::CutConnectorType::Plug,
            ares_core::CutConnectorStyle::Frustum,
        ),
        (
            ares_core::CutConnectorType::Dowel,
            ares_core::CutConnectorStyle::Prism,
        ),
        (
            ares_core::CutConnectorType::Dowel,
            ares_core::CutConnectorStyle::Frustum,
        ),
        (
            ares_core::CutConnectorType::Snap,
            ares_core::CutConnectorStyle::Prism,
        ),
    ];
    for shape in shapes {
        for (kind, style) in &cases {
            if *kind == ares_core::CutConnectorType::Snap
                && shape != ares_core::CutConnectorShape::Circle
            {
                continue;
            }
            for (edge, expected_outside) in [
                ("x", *kind == ares_core::CutConnectorType::Snap),
                ("y", *kind == ares_core::CutConnectorType::Snap),
                (
                    "z",
                    *kind == ares_core::CutConnectorType::Dowel
                        && *style == ares_core::CutConnectorStyle::Frustum,
                ),
            ] {
                let (mut session, state) = open();
                let center = state.center;
                let mut connector = plug_template();
                connector.attributes.kind = *kind;
                connector.attributes.style = *style;
                connector.attributes.shape = shape;
                connector.radius = 1.25;
                connector.height = 3.0;
                connector.rotation = state.rotation;
                let mut center = center;
                if edge == "x" {
                    center[0] += 3.7;
                } else if edge == "y" {
                    center[1] += 5.7;
                } else {
                    center[2] = state.bounds_min[2] + 1.0;
                    session.cut_plane_set_center(center).unwrap();
                    connector.height = 3.0;
                }
                connector.position = [
                    center[0] - state.instance_offset[0],
                    center[1] - state.instance_offset[1],
                    center[2] - state.instance_offset[2],
                ];
                session.cut_connectors_replace(vec![connector]).unwrap();
                let validation = session.cut_connector_validation().unwrap();
                assert_eq!(
                    validation.outside_contour, 0,
                    "{kind:?}/{style:?}/{shape:?} {edge}: {validation:?}"
                );
                assert_eq!(
                    validation.outside_object,
                    u32::from(expected_outside),
                    "{kind:?}/{style:?}/{shape:?} {edge}: {validation:?}"
                );
            }
        }
    }
}
