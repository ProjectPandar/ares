//! SVG emboss core parity against pinned OrcaSlicer 2.5.5 `NSVGUtils.cpp` and
//! `GLGizmoSVG.cpp` warnings through the chain probe.

use std::path::{Path, PathBuf};
use std::process::Command;

use ares_core::emboss::TextMeshOptions;
use ares_core::emboss::svg::{svg_shape, svg_to_mesh};
use serde_json::{Value, json};

use crate::runner::repo_root;

#[path = "emboss_svg/cases.rs"]
mod cases;

use cases::{SVG_FIXTURES, ares_expolygons, json_expolygons};

fn run_probe(probe: &Path, requests: &[Value]) -> Vec<Value> {
    let dir = std::env::temp_dir().join(format!("ares-emboss-svg-{}", std::process::id()));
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
    assert!(output.status.success(), "emboss probe failed: {dir:?}");
    std::str::from_utf8(&output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn svg_root() -> PathBuf {
    repo_root().join("tests/parity/emboss/svg")
}

#[test]
fn svg_emboss_shapes_and_warnings_match_original_nanosvg() {
    let Some(probe) = crate::native_environment::binary("ARES_EMBOSS_TEXT_BIN") else {
        return;
    };
    let root = svg_root();
    let mut requests = Vec::new();
    let mut inputs = Vec::new();
    for name in SVG_FIXTURES {
        let data = std::fs::read_to_string(root.join(name)).unwrap();
        requests.push(json!({"svg": data, "scale": 1.0}));
        inputs.push((name, data));
    }
    let responses = run_probe(probe.as_ref(), &requests);
    assert_eq!(responses.len(), inputs.len());
    for ((name, data), response) in inputs.iter().zip(&responses) {
        if let Some(error) = response.get("error") {
            panic!("{name}: probe error: {error}");
        }
        let actual = svg_shape(data, 1.0)
            .unwrap_or_else(|error| panic!("{name}: Ares svg_shape failed: {error:?}"));
        let native_shapes = response["shapes"].as_array().unwrap();
        assert_eq!(
            native_shapes.len(),
            actual.shapes_with_ids.len(),
            "{name}: shape count"
        );
        let actual_meta: Vec<(u32, bool)> = actual
            .shapes_with_ids
            .iter()
            .map(|shape| (shape.id, shape.is_healed))
            .collect();
        let native_meta: Vec<(u32, bool)> = native_shapes
            .iter()
            .map(|shape| {
                (
                    shape["id"].as_u64().unwrap() as u32,
                    shape["is_healed"].as_bool().unwrap(),
                )
            })
            .collect();
        assert_eq!(actual_meta, native_meta, "{name}: shape metadata");
        for (shape, native) in actual.shapes_with_ids.iter().zip(native_shapes) {
            assert_eq!(
                ares_expolygons(&shape.expolygons),
                json_expolygons(&native["expolygons"]),
                "{name}: shape {} polygons",
                shape.id
            );
        }
        assert_eq!(
            ares_expolygons(&actual.final_expolygons),
            json_expolygons(&response["final"]),
            "{name}: final polygons"
        );
        assert_eq!(
            actual.is_healed, response["final_is_healed"],
            "{name}: healed flag"
        );
        let native_warnings: Vec<String> = response["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .map(|warning| warning.as_str().unwrap().to_owned())
            .collect();
        let warnings = ares_core::emboss::svg::create_shape_warnings(&actual, 1.0);
        assert_eq!(warnings, native_warnings, "{name}: warnings");
        assert_eq!(
            actual.image.shapes.len() as u64,
            response["shape_count"].as_u64().unwrap(),
            "{name}: parsed shape count"
        );
        let size = response["image_size"].as_array().unwrap();
        assert!(
            (actual.image.width - size[0].as_f64().unwrap() as f32).abs() < 1e-3
                && (actual.image.height - size[1].as_f64().unwrap() as f32).abs() < 1e-3,
            "{name}: image size {:?} vs {size:?}",
            [actual.image.width, actual.image.height]
        );
    }
}

#[test]
fn svg_mesh_uses_the_text_orthographic_projection() {
    let data = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10"><rect x="2" y="2" width="6" height="6" fill="#000"/></svg>"##;
    let shape = svg_shape(data, 1.0).unwrap();
    let mesh = svg_to_mesh(
        &shape,
        &TextMeshOptions {
            depth: 2.0,
            is_outside: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(!mesh.vertices.is_empty());
    assert!(
        mesh.vertices
            .iter()
            .all(|v| (v[2] + 0.015).abs() < 1e-6 || (v[2] - 1.985).abs() < 1e-6)
    );
    let xs: Vec<f32> = mesh.vertices.iter().map(|v| v[0]).collect();
    let ys: Vec<f32> = mesh.vertices.iter().map(|v| v[1]).collect();
    assert!((xs.iter().fold(f32::INFINITY, |a, b| a.min(*b)) + 3.0).abs() < 1e-4);
    assert!((xs.iter().fold(f32::NEG_INFINITY, |a, b| a.max(*b)) - 3.0).abs() < 1e-4);
    assert!((ys.iter().fold(f32::INFINITY, |a, b| a.min(*b)) + 3.0).abs() < 1e-4);
    assert!((ys.iter().fold(f32::NEG_INFINITY, |a, b| a.max(*b)) - 3.0).abs() < 1e-4);
}
