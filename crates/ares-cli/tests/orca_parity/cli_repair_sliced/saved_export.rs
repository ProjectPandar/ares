use std::{ffi::OsString, fs::File, io::Read, path::Path};

use super::super::{
    MODEL_MEMBER, Mesh, box_mesh, mesh_fixture, meshes::read_mesh, resaved_by_native,
};
use super::open_top_cube;
use crate::{OrcaRunner, artifacts, case_support::cli_no_check::run};

#[test]
fn saved_3mf_export_removes_duplicate_face_with_repair() {
    compare_cube_export(cube_with_duplicate_face(), true, 12);
}

#[test]
fn saved_3mf_export_preserves_duplicate_face_without_repair() {
    compare_cube_export(cube_with_duplicate_face(), false, 13);
}

#[test]
fn saved_3mf_export_orders_open_cube_vertices_by_first_use() {
    compare_cube_export(open_top_cube(), true, 12);
}

#[test]
fn saved_3mf_export_preserves_open_cube_without_repair() {
    compare_cube_export(open_top_cube(), false, 10);
}

#[test]
fn saved_3mf_export_orders_vertices_after_removing_duplicate() {
    let (vertices, mut faces) = box_mesh([-5.0; 3], [5.0; 3]);
    faces.push(faces[0]);
    compare_cube_export((vertices, faces), true, 12);
}

#[test]
fn saved_3mf_export_preserves_closed_cube_order_under_repair() {
    compare_cube_export(box_mesh([-5.0; 3], [5.0; 3]), true, 12);
}

fn cube_with_duplicate_face() -> Mesh {
    let (mut vertices, mut triangles) = box_mesh([-5.0; 3], [5.0; 3]);
    // The bottom face references vertex 2 before vertex 1. Start in
    // first-use order so only the duplicate changes the mesh here.
    vertices.swap(1, 2);
    for index in triangles.iter_mut().flatten() {
        *index = match *index {
            1 => 2,
            2 => 1,
            other => other,
        };
    }
    triangles.push(triangles[0]);
    (vertices, triangles)
}

fn model_member(path: &Path) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(File::open(path).unwrap()).unwrap();
    let mut bytes = Vec::new();
    archive
        .by_name(MODEL_MEMBER)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    bytes
}

fn compare_cube_export(mesh: Mesh, repair: bool, expected_faces: usize) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("saved-cube-3mf-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let fixture = root.join("cube.3mf");
    std::fs::write(&fixture, mesh_fixture(mesh)).unwrap();
    let input = resaved_by_native(&runner, &root, &fixture);
    let export = |bin: &Path, label: &str| {
        let out = root.join(format!("{label}.3mf"));
        let mut args = Vec::<OsString>::new();
        if repair {
            args.push("--repair".into());
        }
        args.extend([
            "--export-3mf".into(),
            out.clone().into(),
            input.clone().into(),
        ]);
        let result = run(bin, &root, label, &args);
        assert_eq!(result.status.code(), Some(0), "{root:?}");
        out
    };
    let native = export(runner.bin(), "native");
    let expected = read_mesh(&native);
    assert_eq!(expected.1.len(), expected_faces, "{root:?}");
    let ares = export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(read_mesh(&ares), expected, "{root:?}");
    assert_eq!(model_member(&ares), model_member(&native), "{root:?}");
}

/// The unit has unused vertices when its smaller shell is copied out.
#[test]
fn saved_3mf_export_numbers_split_shell_vertices_after_compaction() {
    let vertices = vec![
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 1.0],
        [0.0, 1.0, 0.0],
    ];
    let triangles = vec![
        [0, 1, 2],
        [3, 2, 0],
        [2, 1, 4],
        [2, 4, 0],
        [1, 0, 3],
        [4, 0, 1],
    ];
    compare_cube_export((vertices, triangles), true, 4);
}
