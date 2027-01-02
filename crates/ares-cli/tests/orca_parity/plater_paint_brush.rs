//! TriangleSelector brush/fill parity with libslic3r v2.5.5 (`TriangleSelector.cpp:301-440`):
//! Circle, Sphere, Capsule drags, Smart Fill angles, overhang filters, erase and Erase all over
//! several meshes, instance transforms and camera positions; paint strings every action, then G-code.

use ares_core::{
    ConfigOverrides, PaintBrushPress, PaintChannel, PaintTool, PlaterSession, Point3d,
    ProjectVolumeType, Transform3d,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::process::Command;

use super::assert_oracle_like_native;
use crate::runner::repo_root;

#[path = "plater_paint_brush/mesh.rs"]
mod mesh;
use mesh::{
    Action, Case, Mesh, Rng, Tool, meshes, project_bytes, slope_mesh, transform_rows, transforms,
};

const CASES: usize = 500;
const CUT_PRISM: &str = "tests/parity/planar-cut/cut-prism.3mf";
const MULTIVOLUME: &str = "tests/parity/planar-cut/clone-multivolume.3mf";

#[path = "plater_paint_brush/cases.rs"]
mod cases;
use cases::{actions_for, oracle_request};

fn target_ids(session: &PlaterSession) -> (u32, u32) {
    let object = &session.project().objects()[0];
    let part = object
        .volumes()
        .iter()
        .find(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        .unwrap();
    (object.id(), part.id())
}

/// Mesh to world as the session holds it: the window drops a loaded object to the bed.
fn placement(session: &PlaterSession, (object, volume): (u32, u32)) -> Transform3d {
    let object = session
        .project()
        .objects()
        .iter()
        .find(|candidate| candidate.id() == object)
        .unwrap();
    let volume = object
        .volumes()
        .iter()
        .find(|candidate| candidate.id() == volume)
        .unwrap();
    object.instances()[0].transform().then(volume.transform())
}

fn string_map(strings: Vec<String>) -> BTreeMap<String, String> {
    strings
        .into_iter()
        .enumerate()
        .filter(|(_, text)| !text.is_empty())
        .map(|(triangle, text)| (triangle.to_string(), text))
        .collect()
}

#[test]
fn support_brush_paints_every_triangle_like_triangle_selector() {
    let Some(probe) = crate::native_environment::binary("ARES_TRIANGLE_PAINT_BIN") else {
        return;
    };
    let cut_prism: &'static [u8] = Box::leak(
        std::fs::read(repo_root().join(CUT_PRISM))
            .unwrap()
            .into_boxed_slice(),
    );
    let multivolume: &'static [u8] = Box::leak(
        std::fs::read(repo_root().join(MULTIVOLUME))
            .unwrap()
            .into_boxed_slice(),
    );
    let meshes = meshes();
    let transforms = transforms();
    let mut rng = Rng(0x5eed_0066);
    let mut cases = Vec::new();
    for index in 0..CASES {
        let mesh_kind = index % meshes.len();
        let template = if mesh_kind == 4 {
            multivolume
        } else {
            cut_prism
        };
        let support = index == 0 || index == 10;
        let mesh = meshes[mesh_kind].clone();
        let (instance_transform, part_transform) = transforms[index % transforms.len()];
        let transform = instance_transform.then(part_transform);
        let mut actions = actions_for(&mut rng, &mesh, index);
        if support {
            let points = mesh.triangles[2].map(|index| mesh.vertices[index as usize]);
            let hit = std::array::from_fn(|axis| {
                (points[0][axis] + points[1][axis] + points[2][axis]) / 3.0
            });
            actions = vec![Action {
                tool: Tool::SmartFill,
                triangle: 2,
                hit,
                previous: None,
                camera_mesh: [0.0, 0.0, 120.0],
                radius: 1.0,
                smart_fill_angle: 30.0,
                height: 0.2,
                highlight: 0.0,
                gap_area: 0.0,
                state: 1,
                up: [0.0, 0.0, 1.0],
            }];
        }
        cases.push(Case {
            template,
            mesh,
            instance_transform,
            part_transform,
            transform,
            actions,
            support,
        });
    }
    let base = transforms[0].0;
    for (degrees, cos, sin) in [
        (30.0_f32, 0.866_025_4_f32, 0.5_f32),
        (
            45.0,
            std::f32::consts::FRAC_1_SQRT_2,
            std::f32::consts::FRAC_1_SQRT_2,
        ),
        (60.0, 0.5, 0.866_025_4),
    ] {
        let mesh = slope_mesh(cos, sin);
        let [a, b, c] = mesh.triangles[0].map(|index| mesh.vertices[index as usize]);
        let hit = std::array::from_fn(|axis| (a[axis] + b[axis] + c[axis]) / 3.0);
        for raw_threshold in [degrees - 1.0, degrees] {
            cases.push(Case {
                template: cut_prism,
                mesh: mesh.clone(),
                instance_transform: base,
                part_transform: ares_core::Transform3d::IDENTITY,
                transform: base,
                actions: vec![Action {
                    tool: Tool::Circle,
                    triangle: 0,
                    hit,
                    previous: None,
                    camera_mesh: [0.0, -120.0, 0.0],
                    radius: 20.0,
                    smart_fill_angle: 30.0,
                    height: 0.2,
                    highlight: raw_threshold,
                    gap_area: 0.0,
                    state: 1,
                    up: [0.0, 0.0, 1.0],
                }],
                support: false,
            });
        }
    }
    let mut sessions = Vec::with_capacity(cases.len());
    for case in &mut cases {
        let session = PlaterSession::load(project_bytes(
            case.template,
            &case.mesh,
            case.instance_transform,
            case.part_transform,
            case.support,
        ))
        .unwrap();
        case.transform = placement(&session, target_ids(&session));
        sessions.push(session);
    }
    let case_count = cases.len();
    let input: String = cases
        .iter()
        .map(|case| oracle_request(case).to_string())
        .collect::<Vec<_>>()
        .join("\n");
    let dir = std::env::temp_dir().join(format!("ares-triangle-paint-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("requests.jsonl"), input).unwrap();
    let output = Command::new(&probe)
        .stdin(std::fs::File::open(dir.join("requests.jsonl")).unwrap())
        .output()
        .unwrap();
    std::fs::write(dir.join("oracle.stderr"), &output.stderr).unwrap();
    assert!(
        output.status.success(),
        "triangle-paint probe failed: {:?}",
        dir
    );
    let lines: Vec<&str> = std::str::from_utf8(&output.stdout)
        .unwrap()
        .lines()
        .collect();
    assert_eq!(lines.len(), case_count);
    for (case_index, ((case, mut session), line)) in
        cases.iter().zip(sessions).zip(lines).enumerate()
    {
        let response: Value = serde_json::from_str(line).unwrap();
        assert!(
            response.get("error").is_none(),
            "case {case_index}: {response}"
        );
        let oracle_states = response["states"].as_array().unwrap();
        assert_eq!(oracle_states.len(), case.actions.len());
        let target = target_ids(&session);
        for (action_index, action) in case.actions.iter().enumerate() {
            match action.tool {
                Tool::EraseAll => session.erase_paint(target.0, PaintChannel::Support),
                Tool::GapFill => session
                    .gap_fill(target.0, PaintChannel::Support, action.gap_area)
                    .unwrap(),
                Tool::HeightRange => {
                    session
                        .paint_height_range(
                            (target.0, 0),
                            PaintChannel::Support,
                            (target.1, action.triangle, action.hit),
                            (action.height, action.state),
                        )
                        .unwrap();
                }
                Tool::Fill => {
                    session
                        .paint_facets_angle(
                            target,
                            PaintChannel::Support,
                            (action.triangle, action.hit),
                            (PaintTool::Fill, action.state, Some(action.smart_fill_angle)),
                        )
                        .unwrap();
                }
                tool => {
                    let camera = case.transform.transform_point(Point3d::new(
                        action.camera_mesh[0] as f64,
                        action.camera_mesh[1] as f64,
                        action.camera_mesh[2] as f64,
                    ));
                    session
                        .paint_brush_facets(
                            target,
                            PaintChannel::Support,
                            PaintBrushPress {
                                instance: 0,
                                triangle: action.triangle,
                                hit: action.hit,
                                previous: action.previous,
                                camera: [camera.x as f32, camera.y as f32, camera.z as f32],
                                tool: match tool {
                                    Tool::Circle => PaintTool::Circle,
                                    Tool::Sphere => PaintTool::Sphere,
                                    _ => PaintTool::SmartFill,
                                },
                                radius: action.radius,
                                smart_fill_angle: action.smart_fill_angle,
                                height: 0.2,
                                overhang_threshold_deg: Some(action.highlight),
                                up_direction: Some(action.up),
                                state: action.state,
                            },
                        )
                        .unwrap();
                }
            }
            session
                .release_paint(target.0, PaintChannel::Support)
                .unwrap();
            let strings = session
                .project()
                .objects()
                .iter()
                .find(|object| object.id() == target.0)
                .unwrap()
                .volumes()
                .iter()
                .find(|volume| volume.id() == target.1)
                .unwrap()
                .painted_triangle_strings(PaintChannel::Support);
            let actual = string_map(strings);
            let native: BTreeMap<String, String> = oracle_states[action_index]
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
                .collect();
            assert_eq!(
                actual,
                native,
                "case {case_index} action {action_index} tool mismatch (mesh {}) action {action:?}",
                case_index % meshes.len()
            );
        }
        if case.support {
            let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
            assert_oracle_like_native(
                &format!("paint-brush-support-{case_index}"),
                &mut session,
                oracle,
                1,
            );
        }
    }
}

#[path = "plater_paint_brush/stroke.rs"]
mod stroke;
