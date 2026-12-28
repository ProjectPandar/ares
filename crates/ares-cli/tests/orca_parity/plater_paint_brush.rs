//! TriangleSelector brush/fill parity with libslic3r v2.5.5 (`TriangleSelector.cpp:301-440`):
//! Circle, Sphere, Capsule drags, Smart Fill angles, overhang filters, erase and Erase all over
//! several meshes, instance transforms and camera positions; paint strings every action, then G-code.

use ares_core::{
    ConfigOverrides, PaintBrushPress, PaintChannel, PaintTool, PlaterSession, Point3d,
    ProjectVolumeType,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::process::Command;

use super::assert_oracle_like_native;
use crate::runner::repo_root;

#[path = "plater_paint_brush/mesh.rs"]
mod mesh;
use mesh::{Action, Case, Mesh, Rng, Tool, meshes, project_bytes, transform_rows, transforms};

const CASES: usize = 500;
const CUT_PRISM: &str = "tests/parity/planar-cut/cut-prism.3mf";
const MULTIVOLUME: &str = "tests/parity/planar-cut/clone-multivolume.3mf";

fn random_hit(rng: &mut Rng, mesh: &Mesh) -> (usize, [f32; 3]) {
    let triangle = rng.below(mesh.triangles.len());
    let [a, b, c] = mesh.triangles[triangle].map(|i| mesh.vertices[i as usize]);
    let mut u = rng.unit();
    let mut v = rng.unit();
    if u + v > 1.0 {
        u = 1.0 - u;
        v = 1.0 - v;
    }
    let hit =
        std::array::from_fn(|axis| a[axis] + u * (b[axis] - a[axis]) + v * (c[axis] - a[axis]));
    (triangle, hit)
}

fn random_camera(rng: &mut Rng, index: usize) -> [f32; 3] {
    match index % 4 {
        0 => [
            rng.range(-15.0, 15.0),
            rng.range(-15.0, 15.0),
            rng.range(80.0, 160.0),
        ],
        1 => [
            rng.range(-15.0, 15.0),
            rng.range(-15.0, 15.0),
            rng.range(-160.0, -80.0),
        ],
        2 => {
            let z = rng.range(-1.0, 1.0);
            let angle = rng.range(0.0, std::f32::consts::TAU);
            let x = (1.0 - z * z).sqrt() * angle.cos();
            let y = (1.0 - z * z).sqrt() * angle.sin();
            let distance = rng.range(12.0, 30.0);
            [x * distance, y * distance, z * distance]
        }
        _ => [
            rng.range(60.0, 150.0),
            rng.range(-80.0, 80.0),
            rng.range(-40.0, 60.0),
        ],
    }
}

fn actions_for(rng: &mut Rng, mesh: &Mesh, case_index: usize) -> Vec<Action> {
    let count = 1 + rng.below(6);
    let mut previous: Option<(usize, [f32; 3])> = None;
    let mut actions = Vec::new();
    for action_index in 0..count {
        if rng.below(14) == 0 {
            actions.push(Action {
                tool: Tool::EraseAll,
                triangle: 0,
                hit: [0.0; 3],
                previous: None,
                camera_mesh: [0.0; 3],
                radius: 1.0,
                smart_fill_angle: 30.0,
                highlight: 0.0,
                state: 0,
                up: [0.0, 0.0, 1.0],
            });
            previous = None;
            continue;
        }
        let (triangle, hit) = random_hit(rng, mesh);
        let tool = match rng.below(3) {
            0 => Tool::Circle,
            1 => Tool::Sphere,
            _ => Tool::SmartFill,
        };
        let state = if rng.below(4) == 0 {
            0
        } else {
            1 + rng.below(2) as u8
        };
        let drag = tool != Tool::SmartFill && previous.is_some() && rng.below(3) == 0;
        let previous_hit = if drag { previous } else { None };
        let action = Action {
            tool,
            triangle,
            hit,
            previous: previous_hit,
            camera_mesh: random_camera(rng, case_index + action_index),
            radius: rng.range(0.6, 6.0),
            smart_fill_angle: rng.range(0.0, 90.0),
            highlight: if rng.below(3) == 0 {
                rng.range(0.0, 85.0)
            } else {
                0.0
            },
            state,
            up: [0.0, 0.0, 1.0],
        };
        previous = Some((triangle, hit));
        actions.push(action);
    }
    actions
}

fn oracle_request(case: &Case) -> Value {
    let rows = transform_rows(case.transform);
    let actions: Vec<Value> = case
        .actions
        .iter()
        .map(|action| {
            let camera_world = case
                .transform
                .transform_point(Point3d::new(action.camera_mesh[0] as f64, action.camera_mesh[1] as f64, action.camera_mesh[2] as f64));
            json!({
                "tool": match action.tool {
                    Tool::Circle => "circle",
                    Tool::Sphere => "sphere",
                    Tool::SmartFill => "smartFill",
                    Tool::EraseAll => "eraseAll",
                },
                "tri": action.triangle,
                "hit": action.hit,
                "previous": action.previous.map(|(tri, hit)| json!({"tri": tri, "hit": hit})),
                "camera": [camera_world.x as f32, camera_world.y as f32, camera_world.z as f32],
                "radius": action.radius,
                "smart_fill_angle": action.smart_fill_angle,
                "highlight": if action.highlight > 0.0 { (action.highlight + 1.0).min(90.0) } else { 0.0 },
                "state": action.state,
                "up": action.up,
                "transform": rows,
            })
        })
        .collect();
    json!({
        "vertices": case.mesh.vertices,
        "indices": case.mesh.triangles,
        "actions": actions,
    })
}

fn target_ids(session: &PlaterSession) -> (u32, u32) {
    let object = &session.project().objects()[0];
    let part = object
        .volumes()
        .iter()
        .find(|volume| volume.volume_type() == ProjectVolumeType::ModelPart)
        .unwrap();
    (object.id(), part.id())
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
        let transform = transforms[index % transforms.len()];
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
                highlight: 0.0,
                state: 1,
                up: [0.0, 0.0, 1.0],
            }];
        }
        cases.push(Case {
            template,
            mesh,
            transform,
            actions,
            support,
        });
    }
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
    assert_eq!(lines.len(), CASES);
    for (case_index, (case, line)) in cases.iter().zip(lines).enumerate() {
        let response: Value = serde_json::from_str(line).unwrap();
        assert!(
            response.get("error").is_none(),
            "case {case_index}: {response}"
        );
        let oracle_states = response["states"].as_array().unwrap();
        assert_eq!(oracle_states.len(), case.actions.len());
        let mut session = PlaterSession::load(project_bytes(
            case.template,
            &case.mesh,
            case.transform,
            case.support,
        ))
        .unwrap();
        let target = target_ids(&session);
        for (action_index, action) in case.actions.iter().enumerate() {
            match action.tool {
                Tool::EraseAll => session.erase_paint(target.0, PaintChannel::Support),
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
                                overhang_threshold_deg: Some(action.highlight),
                                up_direction: Some(action.up),
                                state: action.state,
                            },
                        )
                        .unwrap();
                }
            }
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
                "case {case_index} action {action_index} tool mismatch (mesh {})",
                case_index % meshes.len()
            );
        }
        if case.support {
            let oracle = session.save_project(&ConfigOverrides::default()).unwrap();
            assert_oracle_like_native(
                &format!("paint-brush-support-{case_index}"),
                &session,
                oracle,
                1,
            );
        }
    }
}
