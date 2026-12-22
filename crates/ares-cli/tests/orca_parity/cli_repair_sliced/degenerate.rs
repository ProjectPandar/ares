use std::{ffi::OsString, fs, path::Path};

use super::super::cli_no_check::{inventory, run};
use super::{box_mesh, compare_resaved, joined_mesh, mesh_fixture, resaved_by_native};
use crate::{artifacts, native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

fn closed_zero_area_face() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let (mut vertices, mut triangles) = box_mesh([-5.0; 3], [5.0; 3]);
    triangles.retain(|face| *face != [4, 5, 6] && *face != [4, 6, 7]);
    vertices.push([0.0, -5.0, 5.0]);
    triangles.extend([[8, 4, 5], [8, 5, 6], [8, 6, 7], [8, 7, 4]]);
    (vertices, triangles)
}

fn open_top_degenerate_flap() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let (mut vertices, mut triangles) = box_mesh([-5.0; 3], [5.0; 3]);
    triangles.retain(|face| *face != [4, 5, 6] && *face != [4, 6, 7]);
    vertices.push([0.0, -5.0, 5.0]);
    triangles.push([4, 5, 8]);
    (vertices, triangles)
}

fn tetrahedron(shift: [f32; 3]) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let [x, y, z] = shift;
    let vertices = vec![
        [x - 5.0, y - 5.0, z - 5.0],
        [x + 5.0, y - 5.0, z - 5.0],
        [x - 5.0, y + 5.0, z - 5.0],
        [x - 5.0, y - 5.0, z + 5.0],
    ];
    let triangles = vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3]];
    (vertices, triangles)
}

fn isolated_collinear_facet() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    joined_mesh(vec![
        tetrahedron([0.0; 3]),
        (
            vec![[15.0, 0.0, 0.0], [17.0, 0.0, 0.0], [19.0, 0.0, 0.0]],
            vec![[0, 1, 2]],
        ),
    ])
}

fn collinear_loop_centroid_fan() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let sheet = (
        vec![
            [0.0, 0.0, 0.0],
            [2.0, 0.0, 0.0],
            [4.0, 0.0, 0.0],
            [0.0, 4.0, 0.0],
        ],
        vec![[0, 1, 3], [1, 2, 3]],
    );
    joined_mesh(vec![sheet, tetrahedron([20.0, 0.0, 0.0])])
}

#[test]
fn cli_repair_closed_zero_area_face_saved_volume_matches_native() {
    compare_resaved("zero-area-face.3mf", closed_zero_area_face());
}

#[test]
fn cli_repair_open_top_degenerate_flap_saved_volume_matches_native() {
    compare_resaved("degenerate-flap.3mf", open_top_degenerate_flap());
}

#[test]
fn cli_repair_isolated_collinear_facet_saved_volume_matches_native() {
    compare_resaved("isolated-collinear.3mf", isolated_collinear_facet());
}

fn cap_collapse() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    (
        vec![
            [0.0, 0.0, 0.0],
            [-5.0, 0.0, 0.0],
            [5.0, 0.0, 0.0],
            [0.0, 5.0, 0.0],
            [0.0, 2.0, -5.0],
        ],
        vec![[0, 1, 2], [0, 2, 3], [0, 3, 1], [4, 2, 1], [4, 3, 2]],
    )
}

fn strip_collapse() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    (
        vec![
            [-5.0, 0.0, 5.0],
            [-2.0, 0.0, 5.0],
            [2.0, 0.0, 5.0],
            [5.0, 0.0, 5.0],
            [-5.0, 5.0, 5.0],
            [5.0, 5.0, 5.0],
            [-5.0, -5.0, 5.0],
            [5.0, -5.0, 5.0],
            [-5.0, 5.0, -5.0],
            [5.0, 5.0, -5.0],
            [-5.0, -5.0, -5.0],
            [5.0, -5.0, -5.0],
        ],
        vec![
            [0, 3, 2],
            [0, 2, 1],
            [0, 1, 4],
            [1, 5, 4],
            [1, 2, 5],
            [2, 3, 5],
            [0, 6, 7],
            [0, 7, 3],
            [0, 4, 8],
            [0, 8, 10],
            [0, 10, 6],
            [3, 9, 5],
            [3, 11, 9],
            [3, 7, 11],
            [4, 9, 8],
            [4, 5, 9],
            [6, 11, 7],
            [6, 10, 11],
            [10, 8, 9],
        ],
    )
}

fn compare_resaved_failure(name: &str, mesh: (Vec<[f32; 3]>, Vec<[usize; 3]>)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-repair-resaved-failure-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let fixture = root.join(name);
    fs::write(&fixture, mesh_fixture(mesh)).unwrap();
    let resaved = resaved_by_native(&runner, &root, &fixture);
    let mut argv: Vec<OsString> = [
        "--debug",
        "0",
        "--repair",
        "--slice",
        "1",
        "--outputdir",
        "out",
    ]
    .into_iter()
    .map(OsString::from)
    .collect();
    argv.push(resaved.into_os_string());
    let native = run(runner.bin(), &root, "native", &argv);
    let native_cwd = root.join("native/cwd");
    assert_eq!(native.status.code(), Some(156), "{root:?}");
    assert!(!native_cwd.join("out/plate_1.gcode").exists(), "{root:?}");
    let expected = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    let actual = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert!(
        result_comparison_bytes(&actual) == result_comparison_bytes(&expected),
        "complete report differs: {root:?}"
    );
}

#[test]
fn cli_repair_cap_collapse_saved_volume_matches_native() {
    compare_resaved_failure("cap-collapse.3mf", cap_collapse());
}

#[test]
fn cli_repair_strip_collapse_saved_volume_matches_native() {
    compare_resaved("strip-collapse.3mf", strip_collapse());
}

#[test]
fn cli_repair_collinear_loop_centroid_fan_saved_volume_matches_native() {
    compare_resaved("centroid-fan.3mf", collinear_loop_centroid_fan());
}
