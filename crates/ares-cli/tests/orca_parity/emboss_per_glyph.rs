//! Per-glyph surface placement and from-surface offset against pinned OrcaSlicer 2.5.5
//! `TextLines.cpp`, `EmbossJob.cpp` and `Emboss.cpp` through the chain probe.
use std::path::Path;
use std::process::Command;

use ares_core::Transform3d;
use ares_core::emboss::{
    EmbossFont, HorizontalAlign, SurfacePart, TextMeshOptions, TextShapeOptions, VerticalAlign,
    per_glyph_mesh, text_to_mesh,
};
use serde_json::{Value, json};

use crate::runner::repo_root;

const FONT: &str = "HarmonyOS_Sans_SC_Regular.ttf";

fn font_path() -> std::path::PathBuf {
    repo_root().join("OrcaSlicer/resources/fonts").join(FONT)
}

fn run_probe(probe: &Path, requests: &[Value]) -> Vec<Value> {
    let dir = std::env::temp_dir().join(format!("ares-emboss-per-glyph-{}", std::process::id()));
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

fn box_mesh(x: f32, y: f32, z: [f32; 2]) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let vertices = vec![
        [-x, -y, z[0]],
        [x, -y, z[0]],
        [x, y, z[0]],
        [-x, y, z[0]],
        [-x, -y, z[1]],
        [x, -y, z[1]],
        [x, y, z[1]],
        [-x, y, z[1]],
    ];
    let triangles = vec![
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [2, 3, 7],
        [2, 7, 6],
        [0, 4, 7],
        [0, 7, 3],
        [1, 2, 6],
        [1, 6, 5],
    ];
    (vertices, triangles)
}

fn cylinder_mesh(radius: f32, height: f32, segments: usize) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let mut vertices = Vec::new();
    for i in 0..segments {
        let angle = std::f32::consts::TAU * i as f32 / segments as f32;
        let x = radius * angle.cos();
        let z = radius * angle.sin();
        vertices.push([x, -height * 0.5, z]);
        vertices.push([x, height * 0.5, z]);
    }
    let bottom_center = vertices.len() as u32;
    vertices.push([0.0, -height * 0.5, 0.0]);
    let top_center = vertices.len() as u32;
    vertices.push([0.0, height * 0.5, 0.0]);
    let mut triangles = Vec::new();
    for i in 0..segments {
        let next = (i + 1) % segments;
        let (b0, t0) = ((i * 2) as u32, (i * 2 + 1) as u32);
        let (b1, t1) = ((next * 2) as u32, (next * 2 + 1) as u32);
        triangles.push([b0, t0, t1]);
        triangles.push([b0, t1, b1]);
        triangles.push([bottom_center, b1, b0]);
        triangles.push([top_center, t0, t1]);
    }
    (vertices, triangles)
}

fn sphere_mesh(radius: f32, stacks: usize, sectors: usize) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let mut vertices = Vec::new();
    for stack in 0..=stacks {
        let theta = std::f32::consts::PI * stack as f32 / stacks as f32;
        let y = radius * theta.cos();
        let ring = radius * theta.sin();
        for sector in 0..sectors {
            let phi = std::f32::consts::TAU * sector as f32 / sectors as f32;
            vertices.push([ring * phi.cos(), y, ring * phi.sin()]);
        }
    }
    let mut triangles = Vec::new();
    for stack in 0..stacks {
        for sector in 0..sectors {
            let next = (sector + 1) % sectors;
            let a = (stack * sectors + sector) as u32;
            let b = (stack * sectors + next) as u32;
            let c = ((stack + 1) * sectors + sector) as u32;
            let d = ((stack + 1) * sectors + next) as u32;
            if stack > 0 {
                triangles.push([a, c, b]);
            }
            if stack + 1 < stacks {
                triangles.push([b, c, d]);
            }
        }
    }
    (vertices, triangles)
}

fn part(mesh: (Vec<[f32; 3]>, Vec<[u32; 3]>), transform: Transform3d) -> SurfacePart {
    SurfacePart {
        vertices: mesh.0,
        triangles: mesh.1,
        transform,
    }
}

fn part_json(part: &SurfacePart) -> Value {
    json!({
        "vertices": part.vertices,
        "triangles": part.triangles,
        "transform": part.transform.to_column_major().to_vec(),
    })
}

fn shape_options(horizontal: HorizontalAlign, vertical: VerticalAlign) -> TextShapeOptions {
    TextShapeOptions {
        height: 10.0,
        horizontal,
        vertical,
        ..TextShapeOptions::default()
    }
}

fn horizontal_name(value: HorizontalAlign) -> &'static str {
    match value {
        HorizontalAlign::Left => "left",
        HorizontalAlign::Center => "center",
        HorizontalAlign::Right => "right",
    }
}

fn vertical_name(value: VerticalAlign) -> &'static str {
    match value {
        VerticalAlign::Top => "top",
        VerticalAlign::Center => "center",
        VerticalAlign::Bottom => "bottom",
    }
}

fn mesh_values(value: &Value) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let vertices = value["vertices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|point| {
            let point = point.as_array().unwrap();
            [
                point[0].as_f64().unwrap() as f32,
                point[1].as_f64().unwrap() as f32,
                point[2].as_f64().unwrap() as f32,
            ]
        })
        .collect();
    let indices = value["indices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|triangle| {
            let triangle = triangle.as_array().unwrap();
            [
                triangle[0].as_u64().unwrap() as u32,
                triangle[1].as_u64().unwrap() as u32,
                triangle[2].as_u64().unwrap() as u32,
            ]
        })
        .collect();
    (vertices, indices)
}

fn canonical_triangles(vertices: &[[f32; 3]], triangles: &[[u32; 3]]) -> Vec<[[f32; 3]; 3]> {
    let mut result: Vec<[[f32; 3]; 3]> = triangles
        .iter()
        .map(|triangle| {
            let mut corners = triangle.map(|index| vertices[index as usize]);
            corners.sort_by(|a, b| {
                a[0].total_cmp(&b[0])
                    .then(a[1].total_cmp(&b[1]))
                    .then(a[2].total_cmp(&b[2]))
            });
            corners
        })
        .collect();
    result.sort_by(|a, b| {
        a[0][0]
            .total_cmp(&b[0][0])
            .then(a[0][1].total_cmp(&b[0][1]))
            .then(a[0][2].total_cmp(&b[0][2]))
            .then(a[1][0].total_cmp(&b[1][0]))
            .then(a[1][1].total_cmp(&b[1][1]))
            .then(a[1][2].total_cmp(&b[1][2]))
            .then(a[2][0].total_cmp(&b[2][0]))
            .then(a[2][1].total_cmp(&b[2][1]))
            .then(a[2][2].total_cmp(&b[2][2]))
    });
    result
}

struct Case {
    name: &'static str,
    text: &'static str,
    horizontal: HorizontalAlign,
    vertical: VerticalAlign,
    is_outside: bool,
    from_surface: Option<f32>,
    parts: Vec<SurfacePart>,
    text_transform: Transform3d,
}

fn cases() -> Vec<Case> {
    let flat = || part(box_mesh(40.0, 40.0, [-6.0, -1.0]), Transform3d::IDENTITY);
    let cylinder = || part(cylinder_mesh(30.0, 80.0, 32), Transform3d::IDENTITY);
    let sphere = || part(sphere_mesh(40.0, 16, 32), Transform3d::IDENTITY);
    let mut cases = Vec::new();
    for (h_index, horizontal) in [
        HorizontalAlign::Left,
        HorizontalAlign::Center,
        HorizontalAlign::Right,
    ]
    .into_iter()
    .enumerate()
    {
        for (v_index, vertical) in [
            VerticalAlign::Top,
            VerticalAlign::Center,
            VerticalAlign::Bottom,
        ]
        .into_iter()
        .enumerate()
        {
            let index = h_index * 3 + v_index;
            let names: [&'static str; 9] = [
                "flat-left-top",
                "flat-left-center",
                "flat-left-bottom",
                "flat-center-top",
                "flat-center-center",
                "flat-center-bottom",
                "flat-right-top",
                "flat-right-center",
                "flat-right-bottom",
            ];
            cases.push(Case {
                name: names[index],
                text: "AB",
                horizontal,
                vertical,
                is_outside: true,
                from_surface: None,
                parts: vec![flat()],
                text_transform: Transform3d::IDENTITY,
            });
        }
    }
    cases.push(Case {
        name: "cylinder",
        text: "AB",
        horizontal: HorizontalAlign::Center,
        vertical: VerticalAlign::Center,
        is_outside: true,
        from_surface: None,
        parts: vec![cylinder()],
        text_transform: Transform3d::IDENTITY,
    });
    cases.push(Case {
        name: "sphere",
        text: "AB",
        horizontal: HorizontalAlign::Center,
        vertical: VerticalAlign::Center,
        is_outside: true,
        from_surface: None,
        parts: vec![sphere()],
        text_transform: Transform3d::IDENTITY,
    });
    cases.push(Case {
        name: "two-lines",
        text: "AB\nCD",
        horizontal: HorizontalAlign::Center,
        vertical: VerticalAlign::Center,
        is_outside: true,
        from_surface: None,
        parts: vec![flat()],
        text_transform: Transform3d::IDENTITY,
    });
    cases.push(Case {
        name: "two-lines-cylinder",
        text: "AB\nCD",
        horizontal: HorizontalAlign::Left,
        vertical: VerticalAlign::Bottom,
        is_outside: false,
        from_surface: None,
        parts: vec![cylinder()],
        text_transform: Transform3d::IDENTITY,
    });
    cases.push(Case {
        name: "line-leaves-surface",
        text: "AB",
        horizontal: HorizontalAlign::Center,
        vertical: VerticalAlign::Top,
        is_outside: true,
        from_surface: None,
        parts: vec![part(
            box_mesh(40.0, 1.0, [-6.0, -1.0]),
            Transform3d::IDENTITY,
        )],
        text_transform: Transform3d::IDENTITY,
    });
    cases.push(Case {
        name: "from-surface-positive",
        text: "AB",
        horizontal: HorizontalAlign::Center,
        vertical: VerticalAlign::Center,
        is_outside: true,
        from_surface: Some(0.5),
        parts: vec![flat()],
        text_transform: Transform3d::IDENTITY,
    });
    cases.push(Case {
        name: "from-surface-negative",
        text: "AB",
        horizontal: HorizontalAlign::Left,
        vertical: VerticalAlign::Bottom,
        is_outside: false,
        from_surface: Some(-0.75),
        parts: vec![flat()],
        text_transform: Transform3d::IDENTITY,
    });
    cases
}

#[test]
fn per_glyph_surface_meshes_match_original() {
    let Some(probe) = crate::native_environment::binary("ARES_EMBOSS_TEXT_BIN") else {
        return;
    };
    let cases = cases();
    let path = font_path();
    let requests: Vec<Value> = cases
        .iter()
        .map(|case| {
            json!({
                "per_glyph": true,
                "font": path,
                "text": case.text,
                "height": 10.0,
                "horizontal": horizontal_name(case.horizontal),
                "vertical": vertical_name(case.vertical),
                "depth": 2.0,
                "is_outside": case.is_outside,
                "from_surface": case.from_surface,
                "text_transform": case.text_transform.to_column_major().to_vec(),
                "parts": case.parts.iter().map(part_json).collect::<Vec<_>>(),
            })
        })
        .collect();
    let responses = run_probe(probe.as_ref(), &requests);
    assert_eq!(responses.len(), cases.len());
    for (case, response) in cases.iter().zip(&responses) {
        if let Some(error) = response.get("error") {
            panic!("{}: probe error: {error}", case.name);
        }
        let font_data = std::fs::read(&path).unwrap();
        let mut font = EmbossFont::load(&font_data).unwrap();
        let options = TextMeshOptions {
            shape: shape_options(case.horizontal, case.vertical),
            depth: 2.0,
            is_outside: case.is_outside,
            from_surface: case.from_surface,
        };
        let actual = per_glyph_mesh(
            case.text,
            &mut font,
            &options,
            &case.parts,
            case.text_transform,
        )
        .unwrap_or_else(|error| panic!("{}: Ares per_glyph_mesh failed: {error:?}", case.name));
        let (native_vertices, native_indices) = mesh_values(&response["mesh"]);
        assert_eq!(actual.vertices, native_vertices, "{}: vertices", case.name);
        assert_eq!(
            canonical_triangles(&actual.vertices, &actual.indices),
            canonical_triangles(&native_vertices, &native_indices),
            "{}: triangles",
            case.name
        );
    }
}

#[test]
fn flat_from_surface_offset_matches_original() {
    let Some(probe) = crate::native_environment::binary("ARES_EMBOSS_TEXT_BIN") else {
        return;
    };
    let path = font_path();
    let cases = [
        ("from-surface-flat-positive", true, Some(0.5)),
        ("from-surface-flat-negative", false, Some(-0.75)),
        ("from-surface-flat-zero", true, None),
    ];
    let requests: Vec<Value> = cases
        .iter()
        .map(|(_, is_outside, from_surface)| {
            json!({
                "font": path,
                "text": "AB",
                "height": 10.0,
                "horizontal": "center",
                "vertical": "center",
                "depth": 2.0,
                "is_outside": is_outside,
                "from_surface": from_surface,
            })
        })
        .collect();
    let responses = run_probe(probe.as_ref(), &requests);
    for ((name, is_outside, from_surface), response) in cases.iter().zip(&responses) {
        if let Some(error) = response.get("error") {
            panic!("{name}: probe error: {error}");
        }
        let font_data = std::fs::read(&path).unwrap();
        let mut font = EmbossFont::load(&font_data).unwrap();
        let options = TextMeshOptions {
            shape: shape_options(HorizontalAlign::Center, VerticalAlign::Center),
            depth: 2.0,
            is_outside: *is_outside,
            from_surface: *from_surface,
        };
        let actual = text_to_mesh("AB", &mut font, &options).unwrap();
        let (native_vertices, native_indices) = mesh_values(&response["mesh"]);
        assert_eq!(actual.vertices, native_vertices, "{name}: vertices");
        assert_eq!(
            canonical_triangles(&actual.vertices, &actual.indices),
            canonical_triangles(&native_vertices, &native_indices),
            "{name}: triangles"
        );
    }
}
