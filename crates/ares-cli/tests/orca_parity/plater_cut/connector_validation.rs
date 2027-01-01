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
    use ares_core::{
        CutConnectorShape as Shape, CutConnectorStyle as Style, CutConnectorType as Kind,
    };
    const COS1: f64 = 0.999_847_695_156_391_3;
    const S3: f64 = 0.866_025_403_784_438_6;
    const D: f64 = 0.707_106_781_186_547_6;
    const H: f64 = 0.965_925_826_437_334_3;
    let radial = |shape: Shape| match shape {
        Shape::Circle => [-COS1, COS1, -1.0, 1.0],
        Shape::Triangle => [-S3, S3, -0.5, 1.0],
        Shape::Square => [-1.0, 1.0, -1.0, 1.0],
        Shape::Hexagon => [-S3, S3, -1.0, 1.0],
    };
    let dowel_frustum = |shape: Shape| match shape {
        Shape::Circle => [-1.0, 1.0, -1.0, 1.0],
        Shape::Triangle => [-H, D, -H, D],
        Shape::Square => [-D, D, -D, D],
        Shape::Hexagon => [-H, H, -H, H],
    };
    // Unit-mesh extents from the original 2.5.5 meshes (its_make_cylinder,
    // its_make_frustum, its_make_frustum_dowel, its_make_snap).
    let extents = |kind: Kind, style: Style, shape: Shape| -> [f64; 6] {
        let xy = match (kind, style) {
            (Kind::Snap, _) => [
                -1.130_434_782_608_695_6,
                1.130_434_782_608_695_6,
                -0.963_413_268_102_811_7,
                0.963_413_268_102_811_7,
            ],
            (Kind::Dowel, Style::Frustum) => dowel_frustum(shape),
            _ => radial(shape),
        };
        let z = if kind == Kind::Dowel && style == Style::Frustum {
            (-1.0, 1.0)
        } else {
            (0.0, 1.0)
        };
        [xy[0], xy[1], xy[2], xy[3], z.0, z.1]
    };
    let (mut session, _state) = open();
    let radius = 1.25;
    let height = 3.0;
    let mut checked = 0;
    let shapes = [
        Shape::Triangle,
        Shape::Square,
        Shape::Hexagon,
        Shape::Circle,
    ];
    for shape in shapes {
        for kind in [Kind::Plug, Kind::Dowel, Kind::Snap] {
            for style in [Style::Prism, Style::Frustum] {
                let e = extents(kind, style, shape);
                let raw_extents = |r: &[f64; 9]| {
                    let mut x_min = f64::INFINITY;
                    let mut x_max = f64::NEG_INFINITY;
                    let mut y_min = f64::INFINITY;
                    let mut y_max = f64::NEG_INFINITY;
                    let mut z_min = f64::INFINITY;
                    let mut z_max = f64::NEG_INFINITY;
                    for index in 0..8 {
                        let lx = if index & 1 == 0 { e[0] } else { e[1] } * radius;
                        let ly = if index & 2 == 0 { e[2] } else { e[3] } * radius;
                        let lz = if index & 4 == 0 { e[4] } else { e[5] } * height;
                        let x = r[0] * lx + r[3] * ly + r[6] * lz;
                        let y = r[1] * lx + r[4] * ly + r[7] * lz;
                        let z = r[2] * lx + r[5] * ly + r[8] * lz;
                        x_min = x_min.min(x);
                        x_max = x_max.max(x);
                        y_min = y_min.min(y);
                        y_max = y_max.max(y);
                        z_min = z_min.min(z);
                        z_max = z_max.max(z);
                    }
                    [x_min, x_max, y_min, y_max, z_min, z_max]
                };
                let directions = [
                    (0usize, true, "+x"),
                    (0, false, "-x"),
                    (1, true, "+y"),
                    (1, false, "-y"),
                    (2, true, "bottom"),
                    (2, false, "top"),
                ];
                for (axis, positive, name) in directions {
                    let mut chosen = session.cut_plane_set_rotation([0.0, 0.0, 0.0]).unwrap();
                    let mut chosen_offsets = raw_extents(&chosen.rotation);
                    let mut chosen_deg = 0.0;
                    if axis < 2 {
                        let mut best = if positive {
                            chosen_offsets[axis * 2 + 1]
                        } else {
                            -chosen_offsets[axis * 2]
                        };
                        for deg in (5..360).step_by(5) {
                            let state = session
                                .cut_plane_set_rotation([0.0, 0.0, deg as f64])
                                .unwrap();
                            let offsets = raw_extents(&state.rotation);
                            let extent = if positive {
                                offsets[axis * 2 + 1]
                            } else {
                                -offsets[axis * 2]
                            };
                            if extent > best {
                                best = extent;
                                chosen = state;
                                chosen_deg = deg as f64;
                                chosen_offsets = offsets;
                            }
                        }
                        chosen = session
                            .cut_plane_set_rotation([0.0, 0.0, chosen_deg])
                            .unwrap();
                        chosen_offsets = raw_extents(&chosen.rotation);
                    }
                    let r = chosen.rotation;
                    let offset = chosen.instance_offset;
                    let bounds = [chosen.bounds_min, chosen.bounds_max];
                    let extent = chosen_offsets[axis * 2 + usize::from(positive)];
                    let base = match axis {
                        0 => [
                            if positive {
                                bounds[1][0] - extent
                            } else {
                                bounds[0][0] - extent
                            },
                            chosen.center[1],
                            chosen.center[2],
                        ],
                        1 => [
                            chosen.center[0],
                            if positive {
                                bounds[1][1] - extent
                            } else {
                                bounds[0][1] - extent
                            },
                            chosen.center[2],
                        ],
                        _ => [
                            chosen.center[0],
                            chosen.center[1],
                            if positive {
                                bounds[1][2] - extent
                            } else {
                                bounds[0][2] - extent
                            },
                        ],
                    };
                    let sign_cases = if positive {
                        [(-0.01, false), (0.01, true)]
                    } else {
                        [(0.01, false), (-0.01, true)]
                    };
                    for (sign, expected_outside) in sign_cases {
                        let mut world = base;
                        world[axis] += sign;
                        let mut connector = plug_template();
                        connector.attributes.kind = kind;
                        connector.attributes.style = style;
                        connector.attributes.shape = shape;
                        connector.radius = radius as f32;
                        connector.height = height as f32;
                        connector.rotation = r;
                        connector.position = [
                            world[0] - offset[0],
                            world[1] - offset[1],
                            world[2] - offset[2],
                        ];
                        session.cut_connectors_replace(vec![connector]).unwrap();
                        let validation = session.cut_connector_validation().unwrap();
                        assert_eq!(
                            validation.outside_contour, 0,
                            "{kind:?}/{style:?}/{shape:?} {name} {sign}: {validation:?}"
                        );
                        assert_eq!(
                            validation.outside_object,
                            u32::from(expected_outside),
                            "{kind:?}/{style:?}/{shape:?} {name} {sign}: {validation:?}"
                        );
                        checked += 1;
                    }
                }
            }
        }
    }
    // Original +45 Plug/Prism/Triangle +x case: the box support is smaller
    // than the radius there, so the original contour check rejects it first.
    let mut session = session;
    let state = session.cut_plane_set_rotation([0.0, 0.0, 45.0]).unwrap();
    let r = state.rotation;
    let e = extents(Kind::Plug, Style::Prism, Shape::Triangle);
    let mut x_max = f64::NEG_INFINITY;
    for index in 0..8 {
        let lx = if index & 1 == 0 { e[0] } else { e[1] } * radius;
        let ly = if index & 2 == 0 { e[2] } else { e[3] } * radius;
        let lz = if index & 4 == 0 { e[4] } else { e[5] } * height;
        x_max = x_max.max(r[0] * lx + r[3] * ly + r[6] * lz);
    }
    let world = [
        state.bounds_max[0] - x_max + 0.01,
        state.center[1],
        state.center[2],
    ];
    let mut connector = plug_template();
    connector.attributes.shape = Shape::Triangle;
    connector.radius = radius as f32;
    connector.height = height as f32;
    connector.rotation = r;
    connector.position = [
        world[0] - state.instance_offset[0],
        world[1] - state.instance_offset[1],
        world[2] - state.instance_offset[2],
    ];
    session.cut_connectors_replace(vec![connector]).unwrap();
    let validation = session.cut_connector_validation().unwrap();
    assert_eq!(validation.outside_contour, 1, "{validation:?}");
    assert_eq!(validation.outside_object, 0, "{validation:?}");
    assert_eq!(checked, 4 * 3 * 2 * 6 * 2);
}
