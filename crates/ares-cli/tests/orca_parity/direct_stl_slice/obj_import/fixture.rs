use std::fmt::Write as _;

const VERTICES: [[f32; 3]; 8] = [
    [108.0, 122.0, 0.0],
    [118.0, 122.0, 0.0],
    [118.0, 132.0, 0.0],
    [108.0, 132.0, 0.0],
    [108.0, 122.0, 10.0],
    [118.0, 122.0, 10.0],
    [118.0, 132.0, 10.0],
    [108.0, 132.0, 10.0],
];
const TRIANGLES: [[u32; 3]; 12] = [
    [0, 3, 2],
    [0, 2, 1],
    [4, 5, 6],
    [4, 6, 7],
    [0, 1, 5],
    [0, 5, 4],
    [1, 2, 6],
    [1, 6, 5],
    [2, 3, 7],
    [2, 7, 6],
    [3, 0, 4],
    [3, 4, 7],
];

fn vertices(output: &mut String, color: bool) {
    for (index, [x, y, z]) in VERTICES.into_iter().enumerate() {
        if color {
            let [r, g, b] = if index < 4 {
                [0.9, 0.1, 0.1]
            } else {
                [0.1, 0.2, 0.9]
            };
            writeln!(output, "v {x} {y} {z} {r} {g} {b}").unwrap();
        } else {
            writeln!(output, "v {x} {y} {z}").unwrap();
        }
    }
}

fn faces(output: &mut String) {
    for [a, b, c] in TRIANGLES {
        writeln!(output, "f {} {} {}", a + 1, b + 1, c + 1).unwrap();
    }
}

pub(super) fn plain() -> Vec<u8> {
    let mut output = String::new();
    vertices(&mut output, false);
    faces(&mut output);
    output.into_bytes()
}

pub(super) fn vertex_colors() -> Vec<u8> {
    let mut output = String::new();
    vertices(&mut output, true);
    faces(&mut output);
    output.into_bytes()
}

pub(super) fn mtl() -> &'static [u8] {
    b"newmtl red\nKd 0.9 0.1 0.1\nnewmtl blue\nKd 0.1 0.2 0.9\n"
}

pub(super) fn mtl_obj() -> Vec<u8> {
    let mut output = String::from("mtllib cube.mtl\n");
    vertices(&mut output, false);
    for [a, b, c] in TRIANGLES.into_iter().take(6) {
        writeln!(output, "usemtl red").unwrap();
        writeln!(output, "f {} {} {}", a + 1, b + 1, c + 1).unwrap();
    }
    for [a, b, c] in TRIANGLES.into_iter().skip(6) {
        writeln!(output, "usemtl blue").unwrap();
        writeln!(output, "f {} {} {}", a + 1, b + 1, c + 1).unwrap();
    }
    output.into_bytes()
}

pub(super) fn uv_normals_obj() -> Vec<u8> {
    let mut output = String::from("mtllib cube.mtl\n");
    vertices(&mut output, false);
    for corner in 0..4 {
        writeln!(output, "vt {} {}", f32::from(corner as u8) / 4.0, 0.0).unwrap();
    }
    output.push_str("vn 0 0 1\nusemtl red\n");
    for [a, b, c] in TRIANGLES {
        writeln!(
            output,
            "f {}/{}/1 {}/{}/1 {}/{}/1",
            a + 1,
            (a % 4) + 1,
            b + 1,
            (b % 4) + 1,
            c + 1,
            (c % 4) + 1
        )
        .unwrap();
    }
    output.into_bytes()
}

pub(super) fn lost_material_obj() -> Vec<u8> {
    let mut output = String::from("mtllib cube.mtl\n");
    vertices(&mut output, false);
    output.push_str("usemtl missing\n");
    faces(&mut output);
    output.into_bytes()
}

pub(super) fn malformed_mtl() -> &'static [u8] {
    b"newmtl bad\nKd 1 2 nope\n"
}

pub(super) fn malformed_mtl_obj() -> Vec<u8> {
    let mut output = String::from("mtllib bad.mtl\n");
    vertices(&mut output, false);
    output.push_str("usemtl bad\n");
    faces(&mut output);
    output.into_bytes()
}

pub(super) fn assemble_list(path: &str) -> Vec<u8> {
    list(&[(path, 1, &[1])])
}

pub(super) fn list(objects: &[(&str, i32, &[i32])]) -> Vec<u8> {
    let objects = objects
        .iter()
        .map(|(path, count, filaments)| {
            serde_json::json!({
                "path": path,
                "count": count,
                "filaments": filaments,
            })
        })
        .collect::<Vec<_>>();
    serde_json::to_vec(&serde_json::json!({
        "plates": [{
            "plate_name": "p1",
            "need_arrange": false,
            "objects": objects,
        }],
    }))
    .unwrap()
}

const QUADS: [[u32; 4]; 6] = [
    [0, 3, 2, 1],
    [4, 5, 6, 7],
    [0, 1, 5, 4],
    [1, 2, 6, 5],
    [2, 3, 7, 6],
    [3, 0, 4, 7],
];
const RGB4: [[f32; 3]; 4] = [
    [0.9, 0.1, 0.1],
    [0.1, 0.2, 0.9],
    [0.1, 0.8, 0.2],
    [0.95, 0.9, 0.1],
];

fn number(value: f32) -> String {
    let mut text = format!("{value:.6}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}

fn colored(colors: &[[f32; 3]]) -> Vec<u8> {
    let mut output = String::new();
    for (index, [x, y, z]) in VERTICES.into_iter().enumerate() {
        let [r, g, b] = colors[index];
        writeln!(
            output,
            "v {} {} {} {} {} {}",
            number(x),
            number(y),
            number(z),
            number(r),
            number(g),
            number(b)
        )
        .unwrap();
    }
    faces(&mut output);
    output.into_bytes()
}

pub(super) fn three_colors() -> Vec<u8> {
    let colors: [[f32; 3]; 8] = std::array::from_fn(|index| RGB4[index % 3]);
    colored(&colors)
}

pub(super) fn negative_four() -> Vec<u8> {
    let colors: [[f32; 3]; 8] = std::array::from_fn(|index| RGB4[index % 4]);
    let mut output = String::new();
    for (index, [x, y, z]) in VERTICES.into_iter().enumerate() {
        let [r, g, b] = colors[index];
        writeln!(
            output,
            "v {} {} {} {} {} {}",
            number(x),
            number(y),
            number(z),
            number(r),
            number(g),
            number(b)
        )
        .unwrap();
    }
    for [a, b, c] in TRIANGLES {
        writeln!(output, "f {} {} {}", c + 1, b + 1, a + 1).unwrap();
    }
    output.into_bytes()
}

pub(super) fn mtl_three() -> &'static [u8] {
    b"newmtl a\nKd 0.9 0.1 0.1\nnewmtl b\nKa 0.05 0.05 0.05\nKd 0.1 0.2 0.9\nTr 0.5\nnewmtl c\nKa 0.5 0.5 0.5\nKd 0.7 0.8 0.1\n"
}

pub(super) fn quad_mtl_obj() -> Vec<u8> {
    let mut output = String::from("mtllib m.mtl\n");
    for [x, y, z] in VERTICES {
        writeln!(output, "v {} {} {}", number(x), number(y), number(z)).unwrap();
    }
    for (index, [a, b, c, d]) in QUADS.into_iter().enumerate() {
        writeln!(output, "usemtl {}", ["a", "b", "c"][index % 3]).unwrap();
        writeln!(output, "f {} {} {} {}", a + 1, b + 1, c + 1, d + 1).unwrap();
    }
    output.into_bytes()
}

pub(super) fn w4_obj() -> Vec<u8> {
    let mut output = String::new();
    for [x, y, z] in VERTICES {
        writeln!(output, "v {} {} {} 1.0", number(x), number(y), number(z)).unwrap();
    }
    faces(&mut output);
    output.into_bytes()
}

pub(super) fn mtl_map_kd() -> &'static [u8] {
    b"newmtl a\nKd 0.9 0.1 0.1\nnewmtl b\nKa 0.05 0.05 0.05\nKd 0.1 0.2 0.9\nTr 0.5\nnewmtl c\nKa 0.5 0.5 0.5\nKd 0.7 0.8 0.1\nnewmtl z\nmap_Kd -s 1 1 1 t.png\n"
}

pub(super) fn mtl_map_kd_obj() -> Vec<u8> {
    let mut output = String::from("mtllib m.mtl\n");
    for [x, y, z] in VERTICES {
        writeln!(output, "v {} {} {}", number(x), number(y), number(z)).unwrap();
    }
    for (index, [a, b, c]) in TRIANGLES.into_iter().enumerate() {
        writeln!(output, "usemtl {}", ["a", "b"][index % 2]).unwrap();
        writeln!(output, "f {} {} {}", a + 1, b + 1, c + 1).unwrap();
    }
    output.into_bytes()
}

struct GridMesh {
    index: std::collections::HashMap<[i32; 3], u32>,
    vertices: Vec<[i32; 3]>,
    triangles: Vec<[u32; 3]>,
}

impl GridMesh {
    fn vertex(&mut self, point: [i32; 3]) -> u32 {
        if let Some(&id) = self.index.get(&point) {
            return id;
        }
        let id = self.vertices.len() as u32;
        self.index.insert(point, id);
        self.vertices.push(point);
        id
    }

    fn quad(&mut self, (axis, side, i, j): (i32, i32, i32, i32)) {
        let axis = axis as usize;
        let point = |a: i32, b: i32| {
            let mut c = [0; 3];
            c[axis] = side;
            c[(axis + 1) % 3] = a;
            c[(axis + 2) % 3] = b;
            c
        };
        let mut quad = [
            self.vertex(point(i, j)),
            self.vertex(point(i + 1, j)),
            self.vertex(point(i + 1, j + 1)),
            self.vertex(point(i, j + 1)),
        ];
        if side == 0 {
            quad.reverse();
        }
        self.triangles.push([quad[0], quad[1], quad[2]]);
        self.triangles.push([quad[0], quad[2], quad[3]]);
    }
}

pub(super) fn grid_obj(n: i32) -> Vec<u8> {
    let mut mesh = GridMesh {
        index: std::collections::HashMap::new(),
        vertices: Vec::new(),
        triangles: Vec::new(),
    };
    for (axis, side) in [(0, 0), (0, n), (1, 0), (1, n), (2, 0), (2, n)] {
        for i in 0..n {
            for j in 0..n {
                mesh.quad((axis, side, i, j));
            }
        }
    }
    let GridMesh {
        vertices,
        triangles,
        ..
    } = mesh;
    let mut output = String::new();
    for (vertex_index, [px, py, pz]) in vertices.into_iter().enumerate() {
        let color = vertex_index % 32;
        let r = ((color * 7) % 32) as f32 / 31.0;
        let g = ((color * 13 + 5) % 32) as f32 / 31.0;
        let b = ((color * 29 + 11) % 32) as f32 / 31.0;
        let x = 108.0 + 10.0 * px as f32 / n as f32;
        let y = 122.0 + 10.0 * py as f32 / n as f32;
        let z = 10.0 * pz as f32 / n as f32;
        writeln!(
            output,
            "v {} {} {} {} {} {}",
            number(x),
            number(y),
            number(z),
            number(r),
            number(g),
            number(b)
        )
        .unwrap();
    }
    for [a, b, c] in triangles {
        writeln!(output, "f {} {} {}", a + 1, b + 1, c + 1).unwrap();
    }
    output.into_bytes()
}

pub(super) fn entry(path: &str, extra: serde_json::Value) -> serde_json::Value {
    let mut object = serde_json::json!({
        "path": path,
        "count": 1,
        "filaments": [1],
    });
    if let serde_json::Value::Object(extra) = extra {
        for (key, value) in extra {
            object[key] = value;
        }
    }
    object
}

pub(super) fn list_entries(objects: &[serde_json::Value]) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "plates": [{
            "plate_name": "p1",
            "need_arrange": false,
            "objects": objects,
        }],
    }))
    .unwrap()
}
