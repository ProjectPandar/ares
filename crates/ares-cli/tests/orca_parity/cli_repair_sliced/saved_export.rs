use std::{ffi::OsString, path::Path};

use super::super::{box_mesh, mesh_fixture, meshes::read_mesh, resaved_by_native};
use crate::{OrcaRunner, artifacts, case_support::cli_no_check::run};

#[test]
fn saved_3mf_export_removes_duplicate_face_with_repair() {
    compare_cube_export(true);
}

#[test]
fn saved_3mf_export_preserves_duplicate_face_without_repair() {
    compare_cube_export(false);
}

fn cube_with_duplicate_face() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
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

fn compare_cube_export(repair: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("saved-duplicate-cube-3mf-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let fixture = root.join("duplicate.3mf");
    std::fs::write(&fixture, mesh_fixture(cube_with_duplicate_face())).unwrap();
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
        read_mesh(&out)
    };
    let native = export(runner.bin(), "native");
    assert_eq!(native.1.len(), if repair { 12 } else { 13 }, "{root:?}");
    let ares = export(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    assert_eq!(ares, native, "{root:?}");
}
