//! `GLVolume::SinkingContours::update` (`3DScene.cpp:130-185`) parity against the
//! libslic3r 2.5.5 probe (`tools/chain-probe/sinking-contour.nix`).

use std::path::Path;
use std::process::Command;

use ares_core::{Point3d, Transform3d, sinking_contour_band};

const FIXTURE: &str = "tests/parity/sinking-contour/sunk-2mm.3mf";

struct Case {
    name: String,
    vertices: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
    world: Transform3d,
    expected: Option<usize>,
}

fn cube(lo: [f32; 3], hi: [f32; 3]) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let mut vertices = Vec::with_capacity(8);
    for i in 0..8u32 {
        vertices.push([
            if i & 1 == 0 { lo[0] } else { hi[0] },
            if i & 2 == 0 { lo[1] } else { hi[1] },
            if i & 4 == 0 { lo[2] } else { hi[2] },
        ]);
    }
    let faces = vec![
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
    (vertices, faces)
}

fn ring() -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let outer = [[-5.0f32, -5.0], [5.0, -5.0], [5.0, 5.0], [-5.0, 5.0]];
    let inner = [[-2.0f32, -2.0], [2.0, -2.0], [2.0, 2.0], [-2.0, 2.0]];
    let mut vertices = Vec::new();
    for z in [-5.0f32, 5.0] {
        for p in outer.iter().chain(inner.iter()) {
            vertices.push([p[0], p[1], z]);
        }
    }
    let mut triangles = Vec::new();
    for i in 0..4 {
        let next = (i + 1) % 4;
        let (o, on, h, hn) = (i, next, 4 + i, 4 + next);
        let (to, ton, th, thn) = (8 + i, 8 + next, 12 + i, 12 + next);
        triangles.extend([[o, on, hn], [o, hn, h]]);
        triangles.extend([[to, ton, thn], [to, thn, th]]);
        triangles.extend([[o, on, ton], [o, ton, to]]);
        triangles.extend([[h, hn, thn], [h, thn, th]]);
    }
    (vertices, triangles)
}

fn column_major(columns: [[f64; 3]; 3], translation: [f64; 3]) -> Transform3d {
    Transform3d::from_column_major([
        columns[0][0],
        columns[0][1],
        columns[0][2],
        0.0,
        columns[1][0],
        columns[1][1],
        columns[1][2],
        0.0,
        columns[2][0],
        columns[2][1],
        columns[2][2],
        0.0,
        translation[0],
        translation[1],
        translation[2],
        1.0,
    ])
}

fn shift_to_center(vertices: &mut [[f32; 3]], world: Transform3d) -> Transform3d {
    let mut shift = [0.0f32; 3];
    for axis in 0..3 {
        let lo = vertices.iter().map(|v| v[axis]).fold(f32::MAX, f32::min);
        let hi = vertices.iter().map(|v| v[axis]).fold(f32::MIN, f32::max);
        let mut s = (lo + hi) * 0.5;
        for _ in 0..32 {
            let a = vertices
                .iter()
                .map(|v| v[axis] - s)
                .fold(f32::MAX, f32::min);
            let b = vertices
                .iter()
                .map(|v| v[axis] - s)
                .fold(f32::MIN, f32::max);
            let residual = a + b;
            if residual == 0.0 {
                break;
            }
            s += residual * 0.5;
        }
        shift[axis] = s;
    }
    for vertex in vertices.iter_mut() {
        for axis in 0..3 {
            vertex[axis] -= shift[axis];
        }
    }
    let moved = world.transform_point(Point3d::new(
        f64::from(shift[0]),
        f64::from(shift[1]),
        f64::from(shift[2]),
    ));
    let mut c = world.to_column_major();
    c[12] = moved.x;
    c[13] = moved.y;
    c[14] = moved.z;
    Transform3d::from_column_major(c)
}

fn find_fixture_mesh() -> (Vec<[f32; 3]>, Vec<[u32; 3]>, Transform3d) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let bytes = std::fs::read(root.join(FIXTURE)).unwrap();
    let project = ares_core::load_project(&bytes).unwrap();
    let object = &project.objects()[0];
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    for volume in object.volumes() {
        let transform = volume.transform();
        let base = u32::try_from(vertices.len()).unwrap();
        for point in volume.mesh().vertices() {
            let moved = transform.transform_point(*point);
            vertices.push([moved.x as f32, moved.y as f32, moved.z as f32]);
        }
        for triangle in volume.mesh().triangles() {
            triangles.push([triangle[0] + base, triangle[1] + base, triangle[2] + base]);
        }
    }
    let world = object.instances()[0].transform();
    (vertices, triangles, world)
}

fn cases() -> Vec<Case> {
    let mut cases = Vec::with_capacity(7);
    let (centered, cube_faces) = cube([-5.0, -5.0, -5.0], [5.0, 5.0, 5.0]);
    cases.push(Case {
        name: "cube-sunk-2mm".into(),
        vertices: centered.clone(),
        triangles: cube_faces.clone(),
        world: column_major(
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            [0.0, 0.0, -2.0],
        ),
        expected: Some(8),
    });
    cases.push(Case {
        name: "ring-with-hole".into(),
        vertices: ring().0,
        triangles: ring().1,
        world: column_major(
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            [0.0, 0.0, -2.0],
        ),
        expected: None,
    });
    let (mut fixture_vertices, fixture_triangles, fixture_world) = find_fixture_mesh();
    let fixture_world = shift_to_center(&mut fixture_vertices, fixture_world);
    cases.push(Case {
        name: "sunk-2mm-fixture".into(),
        vertices: fixture_vertices,
        triangles: fixture_triangles,
        world: fixture_world,
        expected: Some(8),
    });
    let (mut two_vertices, mut two_triangles) = cube([-7.5, -7.5, -5.0], [2.5, 2.5, 5.0]);
    let (right, right_faces) = cube([-2.5, -2.5, -5.0], [7.5, 7.5, 5.0]);
    let base = two_vertices.len() as u32;
    two_vertices.extend(right);
    two_triangles.extend(
        right_faces
            .into_iter()
            .map(|t| [t[0] + base, t[1] + base, t[2] + base]),
    );
    cases.push(Case {
        name: "two-overlapping-cubes".into(),
        vertices: two_vertices,
        triangles: two_triangles,
        world: column_major(
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            [2.5, 2.5, -2.0],
        ),
        expected: Some(16),
    });
    let angle_x: f64 = 30.0_f64.to_radians();
    let (sx, cx) = angle_x.sin_cos();
    cases.push(Case {
        name: "rotated-scaled".into(),
        vertices: centered.clone(),
        triangles: cube_faces.clone(),
        world: column_major(
            [[1.3, 0.0, 0.0], [0.0, 0.7 * cx, 0.7 * sx], [0.0, -sx, cx]],
            [0.0, 0.0, 0.0],
        ),
        expected: Some(8),
    });
    cases.push(Case {
        name: "standing-on-bed".into(),
        vertices: centered.clone(),
        triangles: cube_faces.clone(),
        world: column_major(
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            [5.0, 5.0, 5.0],
        ),
        expected: Some(0),
    });
    let angle_z: f64 = 20.0_f64.to_radians();
    let (sz, cz) = angle_z.sin_cos();
    let rx = [[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]];
    let rz = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
    let mut r = [[0.0f64; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            r[i][j] = (0..3).map(|k| rz[i][k] * rx[k][j]).sum();
        }
    }
    let columns = [
        [r[0][0], r[1][0], r[2][0]],
        [r[0][1], r[1][1], r[2][1]],
        [r[0][2], r[1][2], r[2][2]],
    ];
    cases.push(Case {
        name: "rotated-x-z-offset".into(),
        vertices: centered,
        triangles: cube_faces,
        world: column_major(columns, [100.3, 87.7, -1.7]),
        expected: None,
    });
    cases
}

fn write_stl(path: &Path, vertices: &[[f32; 3]], triangles: &[[u32; 3]]) {
    for axis in 0..3 {
        let lo = vertices.iter().map(|v| v[axis]).fold(f32::MAX, f32::min);
        let hi = vertices.iter().map(|v| v[axis]).fold(f32::MIN, f32::max);
        assert_eq!(
            lo + hi,
            0.0,
            "STL bounding box centre is not zero on axis {axis}"
        );
    }
    let mut bytes = vec![0u8; 80];
    bytes.extend_from_slice(&(triangles.len() as u32).to_le_bytes());
    for triangle in triangles {
        for _ in 0..3 {
            bytes.extend_from_slice(&0.0f32.to_le_bytes());
        }
        for &index in triangle {
            for coordinate in vertices[index as usize] {
                bytes.extend_from_slice(&coordinate.to_le_bytes());
            }
        }
        bytes.extend_from_slice(&0u16.to_le_bytes());
    }
    std::fs::write(path, bytes).unwrap();
}

fn run_probe(probe: &Path, input: &Path) -> Vec<[f32; 3]> {
    let output = Command::new(probe).arg(input).output().unwrap();
    assert!(
        output.status.success(),
        "probe failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8(output.stdout).unwrap();
    let mut points = Vec::new();
    for line in text.lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        assert_eq!(words.len(), 9, "probe line: {line}");
        let (chunks, _) = words.as_chunks::<3>();
        for chunk in chunks {
            points.push([
                f32::from_bits(u32::from_str_radix(chunk[0], 16).unwrap()),
                f32::from_bits(u32::from_str_radix(chunk[1], 16).unwrap()),
                f32::from_bits(u32::from_str_radix(chunk[2], 16).unwrap()),
            ]);
        }
    }
    points
}

#[test]
fn sinking_contour_matches_libslic3r_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_ORCA_SINKING_CONTOUR_BIN") else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("sinking-contour")
        .tempdir()
        .unwrap();
    for case in cases() {
        let stl = root.path().join(format!("{}.stl", case.name));
        write_stl(&stl, &case.vertices, &case.triangles);
        let input = root.path().join(format!("{}.txt", case.name));
        let matrix: Vec<String> = case
            .world
            .to_column_major()
            .iter()
            .map(|v| format!("{v:?}"))
            .collect();
        std::fs::write(&input, format!("{}\n{}\n", matrix.join(" "), stl.display())).unwrap();
        let expected = run_probe(&probe, &input);
        if let Some(count) = case.expected {
            assert_eq!(
                expected.len() / 3,
                count,
                "{}: probe triangle count",
                case.name
            );
        }
        let actual = sinking_contour_band(&case.vertices, &case.triangles, case.world).unwrap();
        let common = actual.len().min(expected.len());
        for vertex in 0..common {
            let (a, b) = (actual[vertex], expected[vertex]);
            let bits = |p: [f32; 3]| [p[0].to_bits(), p[1].to_bits(), p[2].to_bits()];
            assert_eq!(
                bits(a),
                bits(b),
                "{}: vertex {vertex} (triangle {}): actual {a:?} expected {b:?}",
                case.name,
                vertex / 3
            );
        }
        assert_eq!(
            actual.len(),
            expected.len(),
            "{}: vertex count (actual {} triangles, expected {}); first differing triangle {}",
            case.name,
            actual.len() / 3,
            expected.len() / 3,
            common / 3
        );
    }
}
