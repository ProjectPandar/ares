use super::{
    CUT_PRISM,
    mesh::{Mesh, box_mesh, project_bytes, transform_rows},
    string_map, target_ids,
};
use crate::runner::repo_root;
use ares_core::{PaintBrushPress, PaintChannel, PaintSample, PaintTool, PlaterSession, Point3d};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::process::Command;

fn run_probe(probe: &std::path::Path, requests: &[Value], name: &str) -> Vec<Value> {
    let dir = std::env::temp_dir().join(format!("ares-paint-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let input = requests
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(dir.join("requests.jsonl"), input).unwrap();
    let output = Command::new(probe)
        .stdin(std::fs::File::open(dir.join("requests.jsonl")).unwrap())
        .output()
        .unwrap();
    std::fs::write(dir.join("oracle.stderr"), &output.stderr).unwrap();
    assert!(output.status.success(), "probe failed: {dir:?}");
    std::str::from_utf8(&output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn triangle_center(mesh: &Mesh, triangle: usize) -> [f32; 3] {
    let [a, b, c] = mesh.triangles[triangle].map(|index| mesh.vertices[index as usize]);
    std::array::from_fn(|axis| (a[axis] + b[axis] + c[axis]) / 3.0)
}

#[test]
fn stroke_triangle_fill_and_smart_fill_visit_every_position_like_reference() {
    let Some(probe) = crate::native_environment::binary("ARES_TRIANGLE_PAINT_BIN") else {
        return;
    };
    let template = Box::leak(
        std::fs::read(repo_root().join(CUT_PRISM))
            .unwrap()
            .into_boxed_slice(),
    );
    let mesh = box_mesh(5.0, 5.0, 5.0, false);
    let identity = ares_core::Transform3d::IDENTITY;
    let first = (2usize, triangle_center(&mesh, 2));
    let second = (4usize, triangle_center(&mesh, 4));
    let samples = [
        PaintSample {
            volume: 0,
            triangle: first.0,
            hit: first.1,
        },
        PaintSample {
            volume: 0,
            triangle: second.0,
            hit: second.1,
        },
    ];
    for (tool, probe_tool) in [
        (PaintTool::Triangle, "triangle"),
        (PaintTool::Fill, "fill"),
        (PaintTool::SmartFill, "smartFill"),
    ] {
        let mut session =
            PlaterSession::load(project_bytes(template, &mesh, identity, identity, false)).unwrap();
        let target = target_ids(&session);
        let mut samples = samples;
        for sample in &mut samples {
            sample.volume = target.1;
        }
        let base = PaintBrushPress {
            instance: 0,
            triangle: first.0,
            hit: first.1,
            previous: None,
            camera: [0.0, 0.0, 120.0],
            tool,
            radius: 1.0,
            smart_fill_angle: 30.0,
            height: 0.2,
            overhang_threshold_deg: Some(0.0),
            up_direction: Some([0.0, 0.0, 1.0]),
            state: 1,
        };
        let steps = session
            .paint_brush_stroke((target.0, 0), PaintChannel::Support, base, &samples)
            .unwrap();
        assert_eq!(steps.len(), 1);
        session
            .release_paint(target.0, PaintChannel::Support)
            .unwrap();
        let actual: BTreeMap<String, String> = string_map(
            session
                .project()
                .objects()
                .iter()
                .find(|object| object.id() == target.0)
                .unwrap()
                .volumes()
                .iter()
                .find(|volume| volume.id() == target.1)
                .unwrap()
                .painted_triangle_strings(PaintChannel::Support),
        );
        let rows = transform_rows(identity);
        let actions: Vec<Value> = [first, second]
            .into_iter()
            .map(|(triangle, hit)| {
                json!({
                    "tool": probe_tool,
                    "tri": triangle,
                    "hit": hit,
                    "camera": [0.0, 0.0, 120.0],
                    "radius": 1.0,
                    "smart_fill_angle": 30.0,
                    "highlight": 0.0,
                    "state": 1,
                    "up": [0.0, 0.0, 1.0],
                    "transform": rows,
                })
            })
            .collect();
        let request = json!({
            "vertices": mesh.vertices,
            "indices": mesh.triangles,
            "actions": actions,
        });
        let response = &run_probe(probe.as_ref(), &[request], "positions")[0];
        let expected: BTreeMap<String, String> = response["states"][1]
            .as_object()
            .unwrap()
            .iter()
            .map(|(key, value)| (key.clone(), value.as_str().unwrap().to_owned()))
            .collect();
        assert_eq!(actual, expected, "tool {probe_tool}");
    }
}

#[test]
fn closest_facet_matches_reference_on_edges_corners_and_faces() {
    let Some(probe) = crate::native_environment::binary("ARES_TRIANGLE_PAINT_BIN") else {
        return;
    };
    let mesh = box_mesh(5.0, 5.0, 5.0, false);
    let mut queries: Vec<[f32; 3]> = mesh.vertices.clone();
    for &[a, b, c] in &mesh.triangles {
        let [a, b, c] = [a, b, c].map(|index| mesh.vertices[index as usize]);
        queries.push(std::array::from_fn(|axis| {
            (a[axis] + b[axis] + c[axis]) / 3.0
        }));
        for (p, q) in [(a, b), (b, c), (c, a)] {
            queries.push(std::array::from_fn(|axis| (p[axis] + q[axis]) / 2.0));
        }
    }
    queries.push([0.0, 0.0, 5.0]);
    queries.push([5.0, 0.0, 5.0]);
    queries.push([-5.0, -5.0, 5.0]);
    queries.push([7.0, 0.0, 5.0]);
    let request = json!({
        "vertices": mesh.vertices,
        "indices": mesh.triangles,
        "actions": [],
        "closest": queries,
    });
    let response = &run_probe(probe.as_ref(), &[request], "closest")[0];
    let expected: Vec<usize> = response["closest"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_u64().unwrap() as usize)
        .collect();
    let vertices: Vec<Point3d> = mesh
        .vertices
        .iter()
        .map(|v| Point3d::new(f64::from(v[0]), f64::from(v[1]), f64::from(v[2])))
        .collect();
    for (query, reference) in queries.iter().zip(expected) {
        assert_eq!(
            ares_core::closest_facet(&vertices, &mesh.triangles, *query),
            reference,
            "closest facet for {query:?}"
        );
    }
}
