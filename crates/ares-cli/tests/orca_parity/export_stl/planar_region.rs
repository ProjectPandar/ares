use std::fmt::Write;
use std::fs;

use super::{ares, compare, model_archive, native, write_native_presets};
use crate::{OrcaRunner, case_support::cli_repair_sliced::compare_resaved};

// The two walls are disconnected. Closing the ends joins them while
// keeping the central channel open.
fn open_frame() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let mut vertices = Vec::new();
    for half in [10.0, 5.0] {
        for z in [-5.0, 5.0] {
            vertices.extend([
                [-half, -half, z],
                [half, -half, z],
                [half, half, z],
                [-half, half, z],
            ]);
        }
    }
    let mut triangles = Vec::new();
    for i in 0..4 {
        let next = (i + 1) % 4;
        triangles.push([i, next, 4 + next]);
        triangles.push([i, 4 + next, 4 + i]);
        triangles.push([8 + next, 8 + i, 12 + i]);
        triangles.push([8 + next, 12 + i, 12 + next]);
    }
    (vertices, triangles)
}

/// Open bucket with 101 planar top edges. Plane fitting accumulates the
/// centroid as a sum before dividing, matching CGAL::centroid; adding
/// each point divided by the count drifts above the fit tolerance.
fn flat_hole_101_bucket() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let sides = 101usize;
    let mut vertices = vec![[0.0, 0.0, -5.0]];
    for z in [-5.0, 5.0] {
        for i in 0..sides {
            let angle = std::f64::consts::TAU * i as f64 / sides as f64;
            vertices.push([(5.0 * angle.cos()) as f32, (5.0 * angle.sin()) as f32, z]);
        }
    }
    let bottom = |i: usize| 1 + i % sides;
    let top = |i: usize| 1 + sides + i % sides;
    let mut triangles = Vec::with_capacity(3 * sides);
    for i in 0..sides {
        triangles.push([0, bottom(i + 1), bottom(i)]);
        triangles.push([bottom(i), bottom(i + 1), top(i + 1)]);
        triangles.push([bottom(i), top(i + 1), top(i)]);
    }
    (vertices, triangles)
}

fn mesh_3mf(vertices: &[[f32; 3]], faces: &[[usize; 3]]) -> Vec<u8> {
    let mut xml = String::from(
        r#"<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources><object id="1" type="model"><mesh><vertices>"#,
    );
    for [x, y, z] in vertices {
        write!(xml, r#"<vertex x="{x}" y="{y}" z="{z}"/>"#).unwrap();
    }
    xml += "</vertices><triangles>";
    for [v1, v2, v3] in faces {
        write!(xml, r#"<triangle v1="{v1}" v2="{v2}" v3="{v3}"/>"#).unwrap();
    }
    xml += r#"</triangles></mesh></object></resources><build><item objectid="1" transform="1 0 0 0 1 0 0 0 1 100 100 0"/></build></model>"#;
    model_archive(&xml)
}

fn compare_stl_export(name: &str, vertices: &[[f32; 3]], faces: &[[usize; 3]]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    fs::write(runner.work_dir().join(name), mesh_3mf(vertices, faces)).unwrap();
    write_native_presets(runner.work_dir());
    let expected = native(&runner, name, false, true);
    let actual = ares(&runner, name, false, true);
    compare(&expected, &actual);
}

#[test]
fn cli_repair_planar_frame_saved_volume_matches_native() {
    compare_resaved("frame.3mf", open_frame());
}

#[test]
fn cli_repair_planar_frame_stl_matches_native() {
    let (vertices, faces) = open_frame();
    compare_stl_export("frame.3mf", &vertices, &faces);
}

#[test]
fn cli_repair_planar_large_hole_stl_matches_native() {
    let (vertices, faces) = flat_hole_101_bucket();
    compare_stl_export("large-hole.3mf", &vertices, &faces);
}
