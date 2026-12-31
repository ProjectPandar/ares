//! Loop subdivision (`TriangleMeshDeal.cpp`, `igl::loop`) and the object/part menu's
//! Subdivision mesh command (`GUI_ObjectList.cpp:6608-6705`, `GUI_Factories.cpp:2410-2416`).

use std::io::{Read, Write};
use std::path::Path;
use std::process::Command;

use ares_core::plater::{smooth_mesh_error_notice, smooth_mesh_warning};
use ares_core::{
    ConfigOverrides, IndexedTriangleSet, PaintChannel, PaintTool, PlaterSession, ProjectVolume,
    ProjectVolumeType,
};
use zip::ZipArchive;

use crate::runner::repo_root;

const PAINTED: &str = "tests/parity/painted-beam/painted-split-beam-on.3mf";
const NEGATIVE: &str = "tests/parity/saved-nonordinary-volumes/negative.3mf";
const SAVED_CUT: &str = "tests/parity/export-stl-saved-project/saved-cut.3mf";

fn cube() -> IndexedTriangleSet {
    let v: [[f32; 3]; 8] = [
        [-0.5, -0.5, -0.5],
        [0.5, -0.5, -0.5],
        [0.5, 0.5, -0.5],
        [-0.5, 0.5, -0.5],
        [-0.5, -0.5, 0.5],
        [0.5, -0.5, 0.5],
        [0.5, 0.5, 0.5],
        [-0.5, 0.5, 0.5],
    ];
    let t = [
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
    IndexedTriangleSet {
        vertices: v.into_iter().map(|p| p.map(f32::from)).collect(),
        indices: t.into_iter().map(|f| f.map(|v| v as u32)).collect(),
    }
}

fn icosahedron() -> IndexedTriangleSet {
    let p = std::f32::consts::GOLDEN_RATIO;
    let s = 1.0 / (1.0 + p * p).sqrt();
    let vertices = vec![
        [0.0, s, p * s],
        [0.0, s, -p * s],
        [0.0, -s, p * s],
        [0.0, -s, -p * s],
        [s, p * s, 0.0],
        [s, -p * s, 0.0],
        [-s, p * s, 0.0],
        [-s, -p * s, 0.0],
        [p * s, 0.0, s],
        [p * s, 0.0, -s],
        [-p * s, 0.0, s],
        [-p * s, 0.0, -s],
    ];
    let indices = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    IndexedTriangleSet { vertices, indices }
}

fn open_icosahedron() -> IndexedTriangleSet {
    let mut mesh = icosahedron();
    mesh.indices.pop();
    mesh
}

fn non_manifold_edge() -> IndexedTriangleSet {
    let vertices = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [0.0, -1.0, 0.0],
        [0.0, 0.0, -1.0],
    ];
    let indices = vec![
        [0, 1, 2],
        [0, 3, 1],
        [0, 2, 3],
        [1, 3, 2],
        [0, 1, 4],
        [0, 5, 1],
        [0, 4, 5],
        [1, 5, 4],
    ];
    IndexedTriangleSet { vertices, indices }
}

fn write_raw(path: &Path, mesh: &IndexedTriangleSet) {
    let mut out = std::fs::File::create(path).unwrap();
    out.write_all(&(mesh.vertices.len() as u32).to_le_bytes())
        .unwrap();
    for vertex in &mesh.vertices {
        for value in vertex {
            out.write_all(&value.to_le_bytes()).unwrap();
        }
    }
    out.write_all(&(mesh.indices.len() as u32).to_le_bytes())
        .unwrap();
    for triangle in &mesh.indices {
        for value in triangle {
            out.write_all(&value.to_le_bytes()).unwrap();
        }
    }
}

fn read_raw(path: &Path) -> IndexedTriangleSet {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    let mut cursor = 0usize;
    let read_u32 = |bytes: &[u8], cursor: &mut usize| {
        let value = u32::from_le_bytes(bytes[*cursor..*cursor + 4].try_into().unwrap());
        *cursor += 4;
        value
    };
    let count = read_u32(&bytes, &mut cursor) as usize;
    let mut vertices = Vec::with_capacity(count);
    for _ in 0..count {
        let mut point = [0.0f32; 3];
        for value in &mut point {
            *value = f32::from_bits(read_u32(&bytes, &mut cursor));
        }
        vertices.push(point);
    }
    let count = read_u32(&bytes, &mut cursor) as usize;
    let mut indices = Vec::with_capacity(count);
    for _ in 0..count {
        indices.push([
            read_u32(&bytes, &mut cursor),
            read_u32(&bytes, &mut cursor),
            read_u32(&bytes, &mut cursor),
        ]);
    }
    IndexedTriangleSet { vertices, indices }
}

fn run_probe(probe: &Path, input: &Path, output: &Path) -> (bool, u32, u32) {
    let result = Command::new(probe).args([input, output]).output().unwrap();
    assert!(
        result.status.success(),
        "smooth probe failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let line = String::from_utf8(result.stdout).unwrap();
    assert!(line.contains("\"ok\":true"), "{line}");
    let count = |key: &str| {
        line.split(&format!("\"{key}\":"))
            .nth(1)
            .and_then(|rest| rest.split([',', '}']).next())
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap()
    };
    (true, count("vertices"), count("triangles"))
}

#[test]
fn smooth_mesh_matches_original_probe() {
    let Some(probe) = crate::native_environment::binary("ARES_SMOOTH_MESH_BIN") else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("ares-smooth-mesh-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, mesh) in [
        ("cube", cube()),
        ("sphere", icosahedron()),
        ("open", open_icosahedron()),
        ("non-manifold-edge", non_manifold_edge()),
    ] {
        let input = dir.join(format!("{name}.raw"));
        let output = dir.join(format!("{name}.out.raw"));
        write_raw(&input, &mesh);
        let (_, vertices, triangles) = run_probe(probe.as_ref(), &input, &output);
        let expected = read_raw(&output);
        assert_eq!(expected.vertices.len() as u32, vertices, "{name}");
        assert_eq!(expected.indices.len() as u32, triangles, "{name}");
        let actual = ares_core::smooth_triangle_mesh(&mesh)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(actual.vertices, expected.vertices, "{name}: vertices");
        assert_eq!(actual.indices, expected.indices, "{name}: indices");
    }
    let mut invalid = cube();
    invalid.indices[0][0] = 99;
    assert!(ares_core::smooth_triangle_mesh(&invalid).is_err());
    let mut unused = cube();
    unused.vertices.push([9.0, 8.0, 7.0]);
    assert_eq!(
        ares_core::smooth_triangle_mesh(&unused)
            .unwrap()
            .vertices
            .last(),
        Some(&[9.0, 8.0, 7.0])
    );
}

fn find_volume(session: &PlaterSession, object: u32, volume: u32) -> &ProjectVolume {
    session
        .project()
        .objects()
        .iter()
        .find(|item| item.id() == object)
        .unwrap()
        .volumes()
        .iter()
        .find(|item| item.id() == volume)
        .unwrap()
}

fn model_parts(session: &PlaterSession, object: u32) -> Vec<(u32, u32)> {
    session
        .project()
        .objects()
        .iter()
        .find(|item| item.id() == object)
        .unwrap()
        .volumes()
        .iter()
        .filter(|item| item.volume_type() == ProjectVolumeType::ModelPart)
        .map(|item| (item.id(), item.mesh().triangles().len() as u32))
        .collect()
}

fn paint(session: &mut PlaterSession, object: u32, volume: u32, channel: PaintChannel, state: u8) {
    let target = find_volume(session, object, volume);
    let triangle = target.mesh().triangles()[0];
    let hit = triangle.map(|index| {
        let point = target.mesh().vertices()[index as usize];
        [point.x as f32, point.y as f32, point.z as f32]
    });
    let hit = std::array::from_fn(|axis| (hit[0][axis] + hit[1][axis] + hit[2][axis]) / 3.0);
    session
        .paint_facets(
            (object, volume),
            channel,
            (0, hit),
            (PaintTool::Triangle, state),
        )
        .unwrap();
    session.release_paint(object, channel).unwrap();
}

fn tiny_tetrahedron_stl() -> Vec<u8> {
    let scale = 0.04f32;
    let vertices = [
        [0.0, 0.0, 0.0],
        [scale, 0.0, 0.0],
        [0.0, scale, 0.0],
        [0.0, 0.0, scale],
    ];
    let faces = [[0usize, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
    let mut bytes = vec![0u8; 80];
    bytes[..9].copy_from_slice(b"ares test");
    bytes.extend_from_slice(&(faces.len() as u32).to_le_bytes());
    for face in faces {
        let [a, b, c] = face.map(|index| vertices[index]);
        let u = std::array::from_fn::<f32, 3, _>(|axis| b[axis] - a[axis]);
        let v = std::array::from_fn::<f32, 3, _>(|axis| c[axis] - a[axis]);
        let normal = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        for value in normal.into_iter().chain(a).chain(b).chain(c) {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&0u16.to_le_bytes());
    }
    bytes
}

#[test]
fn smooth_mesh_whole_object_painting_and_keep_painting() {
    let mut session =
        PlaterSession::load(std::fs::read(repo_root().join(PAINTED)).unwrap()).unwrap();
    let object = session.project().objects()[0].id();
    let parts = model_parts(&session, object);
    assert!(parts.len() >= 2);
    let (first, first_faces) = parts[0];
    paint(&mut session, object, first, PaintChannel::Color, 4);
    assert!(find_volume(&session, object, first).is_painted(PaintChannel::Color));
    assert_eq!(session.smooth_mesh(object, None, false).unwrap(), None);
    for (volume_id, faces) in &parts {
        assert_eq!(
            find_volume(&session, object, *volume_id)
                .mesh()
                .triangles()
                .len() as u32,
            faces * 4,
            "volume {volume_id}"
        );
    }
    assert!(!find_volume(&session, object, first).is_painted(PaintChannel::Color));
    assert_eq!(
        first_faces * 4,
        find_volume(&session, object, first)
            .mesh()
            .triangles()
            .len() as u32
    );

    // A tiny closed tetrahedron keeps its faces within the remap tolerance: keep_painting restores it.
    let mut tetra =
        PlaterSession::load_model_file(&tiny_tetrahedron_stl(), "tiny-tetra.stl").unwrap();
    let object = tetra.project().objects()[0].id();
    let (volume, faces) = model_parts(&tetra, object)[0];
    paint(&mut tetra, object, volume, PaintChannel::Color, 4);
    assert!(find_volume(&tetra, object, volume).is_painted(PaintChannel::Color));
    assert_eq!(tetra.smooth_mesh(object, None, true).unwrap(), None);
    assert_eq!(
        find_volume(&tetra, object, volume).mesh().triangles().len() as u32,
        faces * 4
    );
    assert!(find_volume(&tetra, object, volume).is_painted(PaintChannel::Color));
}

#[test]
fn smooth_mesh_part_selection_keeps_other_parts_and_painting() {
    let mut session =
        PlaterSession::load(std::fs::read(repo_root().join(NEGATIVE)).unwrap()).unwrap();
    let object = session.project().objects()[0].id();
    let parts = model_parts(&session, object);
    assert!(parts.len() >= 2);
    let (first, first_faces) = parts[0];
    let (second, second_faces) = parts[1];
    paint(&mut session, object, first, PaintChannel::Color, 4);
    let result = session.smooth_mesh(object, Some(second), false).unwrap();
    assert_eq!(result, None);
    assert_eq!(
        find_volume(&session, object, second)
            .mesh()
            .triangles()
            .len() as u32,
        second_faces * 4
    );
    assert_eq!(
        find_volume(&session, object, first)
            .mesh()
            .triangles()
            .len() as u32,
        first_faces
    );
    assert!(find_volume(&session, object, first).is_painted(PaintChannel::Color));
}

#[test]
fn smooth_mesh_cut_object_keeps_cut_information() {
    let mut session =
        PlaterSession::load(std::fs::read(repo_root().join(SAVED_CUT)).unwrap()).unwrap();
    let object = session.project().objects()[0].id();
    assert!(session.project().objects()[0].is_cut());
    let (volume, faces) = model_parts(&session, object)[0];
    let result = session.smooth_mesh(object, None, false).unwrap();
    assert_eq!(result, None);
    assert_eq!(
        find_volume(&session, object, volume)
            .mesh()
            .triangles()
            .len() as u32,
        faces * 4
    );
    assert!(session.project().objects()[0].is_cut());
    let saved = session.save_project(&ConfigOverrides::default()).unwrap();
    let mut archive = ZipArchive::new(std::io::Cursor::new(saved)).unwrap();
    assert!(archive.by_name("Metadata/cut_information.xml").is_ok());
}

#[test]
fn smooth_mesh_messages_match_original() {
    assert_eq!(smooth_mesh_warning("Cube", false, 1_000_000), None);
    assert_eq!(
        smooth_mesh_warning("Cube", false, 1_000_001).as_deref(),
        Some(
            "Object \"Cube\" will exceed 1 million faces after this subdivision, which may increase slicing time. Do you want to continue?"
        )
    );
    assert_eq!(
        smooth_mesh_warning("Part1", true, 1_000_001).as_deref(),
        Some(
            "Part \"Part1\" will exceed 1 million faces after this subdivision, which may increase slicing time. Do you want to continue?"
        )
    );
    assert_eq!(
        smooth_mesh_error_notice("Part1"),
        "\"Part1\" part's mesh contains errors. Please repair it first."
    );
}
