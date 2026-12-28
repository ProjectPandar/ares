//! Procedure-generated meshes, transforms and 3MF rewriting for the paint brush oracle.

use super::super::super::plater_archive::rewrite_archive;
use ares_core::Transform3d;

#[derive(Clone)]
pub(super) struct Mesh {
    pub(super) vertices: Vec<[f32; 3]>,
    pub(super) triangles: Vec<[u32; 3]>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Tool {
    Circle,
    Sphere,
    SmartFill,
    EraseAll,
}

#[derive(Clone)]
pub(super) struct Action {
    pub(super) tool: Tool,
    pub(super) triangle: usize,
    pub(super) hit: [f32; 3],
    pub(super) previous: Option<(usize, [f32; 3])>,
    pub(super) camera_mesh: [f32; 3],
    pub(super) radius: f32,
    pub(super) smart_fill_angle: f32,
    pub(super) highlight: f32,
    pub(super) state: u8,
    pub(super) up: [f32; 3],
}

#[derive(Clone)]
pub(super) struct Case {
    pub(super) template: &'static [u8],
    pub(super) mesh: Mesh,
    pub(super) transform: Transform3d,
    pub(super) actions: Vec<Action>,
    pub(super) support: bool,
}

pub(super) struct Rng(pub(super) u64);
impl Rng {
    pub(super) fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    pub(super) fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    pub(super) fn unit(&mut self) -> f32 {
        self.next() as f32 / (1u64 << 31) as f32
    }
    pub(super) fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
}

pub(super) fn box_mesh(x: f32, y: f32, z: f32, open: bool) -> Mesh {
    let vertices = vec![
        [-x, -y, -z],
        [x, -y, -z],
        [-x, y, -z],
        [x, y, -z],
        [-x, -y, z],
        [x, -y, z],
        [-x, y, z],
        [x, y, z],
    ];
    let mut triangles = vec![
        [0, 2, 1],
        [1, 2, 3],
        [4, 5, 6],
        [5, 7, 6],
        [0, 1, 4],
        [1, 5, 4],
        [2, 6, 3],
        [3, 6, 7],
        [0, 4, 2],
        [2, 4, 6],
        [1, 3, 5],
        [3, 7, 5],
    ];
    if open {
        triangles.truncate(10);
    }
    Mesh {
        vertices,
        triangles,
    }
}

pub(super) fn sphere_mesh(radius: f32, slices: usize, stacks: usize) -> Mesh {
    let mut vertices = Vec::new();
    for stack in 0..=stacks {
        let phi = std::f32::consts::PI * stack as f32 / stacks as f32;
        for slice in 0..slices {
            let theta = 2.0 * std::f32::consts::PI * slice as f32 / slices as f32;
            vertices.push([
                radius * phi.sin() * theta.cos(),
                radius * phi.sin() * theta.sin(),
                radius * phi.cos(),
            ]);
        }
    }
    let mut triangles = Vec::new();
    for stack in 0..stacks {
        for slice in 0..slices {
            let next = (slice + 1) % slices;
            let a = stack * slices + slice;
            let b = stack * slices + next;
            let c = (stack + 1) * slices + slice;
            let d = (stack + 1) * slices + next;
            if stack != 0 {
                triangles.push([a as u32, c as u32, b as u32]);
            }
            if stack + 1 != stacks {
                triangles.push([b as u32, c as u32, d as u32]);
            }
        }
    }
    Mesh {
        vertices,
        triangles,
    }
}

pub(super) fn meshes() -> [Mesh; 5] {
    [
        box_mesh(5.0, 5.0, 5.0, false),
        sphere_mesh(6.0, 12, 8),
        box_mesh(10.0, 10.0, 0.25, false),
        box_mesh(5.0, 5.0, 5.0, true),
        box_mesh(4.0, 4.0, 4.0, false),
    ]
}

pub(super) fn transforms() -> Vec<Transform3d> {
    let mut rows: Vec<[[f64; 4]; 3]> = vec![
        [
            [1.0, 0.0, 0.0, 30.0],
            [0.0, 1.0, 0.0, 30.0],
            [0.0, 0.0, 1.0, 20.0],
        ],
        [
            [0.0, -1.0, 0.0, 30.0],
            [1.0, 0.0, 0.0, 30.0],
            [0.0, 0.0, 1.0, 20.0],
        ],
        [
            [-1.0, 0.0, 0.0, 30.0],
            [0.0, 1.0, 0.0, 30.0],
            [0.0, 0.0, 1.0, 20.0],
        ],
        [
            [2.0, 0.0, 0.0, 30.0],
            [0.0, 1.0, 0.0, 30.0],
            [0.0, 0.0, 0.5, 20.0],
        ],
        [
            [1.0, 0.0, 0.0, 40.0],
            [0.0, 1.5, 0.0, 25.0],
            [0.0, 0.0, 1.0, 15.0],
        ],
    ];
    for (angle, mirror, scale) in [
        (37.0_f64, 1.0, [1.0, 2.0, 0.5]),
        (120.0, -1.0, [1.5, 1.0, 2.0]),
    ] {
        let (sin, cos) = angle.to_radians().sin_cos();
        rows.push([
            [mirror * cos * scale[0], -sin * scale[1], 0.0, 35.0],
            [mirror * sin * scale[0], cos * scale[1], 0.0, 35.0],
            [0.0, 0.0, scale[2], 18.0],
        ]);
    }
    rows.into_iter()
        .map(|r| {
            let values = [
                r[0][0], r[1][0], r[2][0], r[0][1], r[1][1], r[2][1], r[0][2], r[1][2], r[2][2],
                r[0][3], r[1][3], r[2][3],
            ];
            let attr = values
                .iter()
                .map(|v| format!("{v:?}"))
                .collect::<Vec<_>>()
                .join(" ");
            Transform3d::parse_3mf(&attr).unwrap()
        })
        .collect()
}

pub(super) fn transform_attr(transform: Transform3d) -> String {
    let m = transform.to_column_major();
    let values: Vec<f64> = (0..3)
        .flat_map(|column| (0..3).map(move |row| m[column * 4 + row]))
        .chain((0..3).map(|row| m[12 + row]))
        .collect();
    values
        .iter()
        .map(|v| format!("{v:?}"))
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn transform_rows(transform: Transform3d) -> [[f64; 4]; 4] {
    let m = transform.to_column_major();
    std::array::from_fn(|row| std::array::from_fn(|column| m[column * 4 + row]))
}

fn mesh_xml(mesh: &Mesh) -> (String, String) {
    let vertices = format!(
        "<vertices>\n{}</vertices>",
        mesh.vertices
            .iter()
            .map(|v| format!(
                "<vertex x=\"{:?}\" y=\"{:?}\" z=\"{:?}\"/>\n",
                v[0], v[1], v[2]
            ))
            .collect::<String>()
    );
    let triangles = format!(
        "<triangles>\n{}</triangles>",
        mesh.triangles
            .iter()
            .map(|t| format!(
                "<triangle v1=\"{}\" v2=\"{}\" v3=\"{}\"/>\n",
                t[0], t[1], t[2]
            ))
            .collect::<String>()
    );
    (vertices, triangles)
}

fn replace_block(text: &str, open: &str, close: &str, replacement: &str) -> Option<String> {
    let start = text.find(open)?;
    let end = start + text[start..].find(close)? + close.len();
    Some(format!("{}{}{}", &text[..start], replacement, &text[end..]))
}

fn replace_item_transform(text: &str, attr: &str) -> Option<String> {
    let item = text.find("<item ")?;
    let transform = item + text[item..].find("transform=\"")? + "transform=\"".len();
    let end = transform + text[transform..].find('"')?;
    Some(format!("{}{}{}", &text[..transform], attr, &text[end..]))
}

pub(super) fn project_bytes(
    template: &[u8],
    mesh: &Mesh,
    transform: Transform3d,
    support: bool,
) -> Vec<u8> {
    let (vertices, triangles) = mesh_xml(mesh);
    let attr = transform_attr(transform);
    rewrite_archive(template, |name, text| match name {
        "3D/3dmodel.model" => replace_item_transform(text, &attr),
        "Metadata/project_settings.config" if support => {
            Some(text.replace("\"enable_support\": \"0\"", "\"enable_support\": \"1\""))
        }
        name if name.starts_with("3D/Objects/") => replace_block(
            &replace_block(text, "<vertices>", "</vertices>", &vertices)?,
            "<triangles>",
            "</triangles>",
            &triangles,
        ),
        _ => None,
    })
}
