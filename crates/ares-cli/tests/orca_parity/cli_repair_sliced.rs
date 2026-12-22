use std::path::{Path, PathBuf};
use std::{ffi::OsString, fs};

use super::cli_no_check::{gcode, inventory, run};
use crate::{artifacts, native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

const MODEL_MEMBER: &str = "3D/Objects/cube10.stl_1.model";

fn tracked_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/parity/orca_cli_ender3.3mf")
}

#[path = "cli_repair_sliced/meshes.rs"]
mod meshes;

#[path = "cli_repair_sliced/contacts.rs"]
mod contacts;
#[path = "cli_repair_sliced/cubic.rs"]
mod cubic;
#[path = "cli_repair_sliced/degenerate.rs"]
mod degenerate;
#[path = "cli_repair_sliced/empty.rs"]
mod empty;
#[path = "cli_repair_sliced/facet_meshes.rs"]
mod facet_meshes;
#[path = "cli_repair_sliced/holes.rs"]
mod holes;
#[path = "cli_repair_sliced/winding.rs"]
mod winding;

use meshes::{
    U_POLYGON, box_and_holed_box, corner_pushed_cube, double_holed_box, exported_mesh,
    flipped_cube, folded_cube, holed_box, l_prism, mesh_fixture, prism,
};

#[test]
fn cli_repair_sliced_route_control_matches_native() {
    compare(&["--slice", "1"], false);
}

#[test]
fn cli_repair_before_slice_matches_native() {
    compare(&["--repair", "--slice", "1"], false);
}

#[test]
fn cli_repair_after_slice_matches_native() {
    compare(&["--slice", "1", "--repair"], false);
}

#[test]
fn cli_repair_false_matches_native() {
    compare(&["--repair=false", "--slice", "1"], false);
}

#[test]
fn cli_repair_nonconvex_saved_volume_matches_native() {
    let fixture = materialize("lprism.3mf", &mesh_fixture(l_prism()));
    compare_input(&fixture, &["--repair", "--slice", "1"], None);
}

#[test]
fn cli_repair_ushape_saved_volume_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-repair-ushape-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let fixture = root.join("ushape.3mf");
    fs::write(&fixture, mesh_fixture(prism(&U_POLYGON))).unwrap();
    let resaved = resaved_by_native(&runner, &root, &fixture);
    compare_input(&resaved, &["--repair", "--slice", "1"], None);
}

#[test]
fn cli_repair_widespread_corner_saved_volume_matches_native() {
    compare_resaved("corner.3mf", corner_pushed_cube());
}

#[test]
fn cli_repair_folded_cube_saved_volume_matches_native() {
    compare_resaved("folded.3mf", folded_cube());
}

#[test]
fn cli_repair_two_boxes_saved_volume_matches_native() {
    compare_resaved("two-boxes.3mf", two_boxes());
}

#[test]
fn cli_repair_inverted_inner_saved_volume_matches_native() {
    compare_resaved("inverted-inner.3mf", box_with_inverted_inner());
}

#[test]
fn cli_repair_two_l_prisms_saved_volume_matches_native() {
    compare_resaved("two-lprisms.3mf", two_l_prisms());
}

#[test]
fn cli_repair_holed_box_saved_volume_matches_native() {
    compare_resaved("holed-box.3mf", holed_box());
}

#[test]
fn cli_repair_double_holed_box_saved_volume_matches_native() {
    compare_resaved("double-holed-box.3mf", double_holed_box());
}

#[test]
fn cli_repair_box_and_holed_box_saved_volume_matches_native() {
    compare_resaved("box-and-holed-box.3mf", box_and_holed_box());
}

#[test]
fn cli_repair_export_3mf_holed_box_mesh_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-repair-export3mf-holed-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let fixture = materialize("holed.3mf", &mesh_fixture(holed_box()));
    let resaved = resaved_by_native(&runner, &root, &fixture);
    let expected = exported_mesh(runner.bin(), &root, "native", &resaved);
    let actual = exported_mesh(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &resaved,
    );
    assert_eq!(actual, expected, "{root:?}");
}

#[test]
fn cli_repair_export_3mf_inverted_inner_mesh_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-repair-export3mf-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let fixture = materialize("inner.3mf", &mesh_fixture(box_with_inverted_inner()));
    let resaved = resaved_by_native(&runner, &root, &fixture);
    let expected = exported_mesh(runner.bin(), &root, "native", &resaved);
    let actual = exported_mesh(
        Path::new(env!("CARGO_BIN_EXE_ares")),
        &root,
        "ares",
        &resaved,
    );
    assert_eq!(actual, expected, "{root:?}");
}

/// Closed box between opposite corners, wound outward.
fn box_mesh(lo: [f32; 3], hi: [f32; 3]) -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let [x0, y0, z0] = lo;
    let [x1, y1, z1] = hi;
    let vertices = vec![
        [x0, y0, z0],
        [x1, y0, z0],
        [x1, y1, z0],
        [x0, y1, z0],
        [x0, y0, z1],
        [x1, y0, z1],
        [x1, y1, z1],
        [x0, y1, z1],
    ];
    let triangles = [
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
    ]
    .into_iter()
    .collect();
    (vertices, triangles)
}

type Mesh = (Vec<[f32; 3]>, Vec<[usize; 3]>);

fn joined_mesh(parts: Vec<Mesh>) -> Mesh {
    let (mut vertices, mut triangles) = (Vec::new(), Vec::new());
    for (part_vertices, part_triangles) in parts {
        let offset = vertices.len();
        vertices.extend(part_vertices);
        triangles.extend(
            part_triangles
                .into_iter()
                .map(|[a, b, c]| [a + offset, b + offset, c + offset]),
        );
    }
    (vertices, triangles)
}

/// Two disjoint convex boxes with a gap in x, distinct vertices.
fn two_boxes() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    joined_mesh(vec![
        box_mesh([-5.0, -5.0, -5.0], [-1.0, 5.0, 5.0]),
        box_mesh([1.0, -5.0, -5.0], [5.0, 5.0, 5.0]),
    ])
}

/// Closed outer box with an inverted inner box strictly inside it.
fn box_with_inverted_inner() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let (vertices, triangles) = box_mesh([-2.5, -2.5, -2.5], [2.5, 2.5, 2.5]);
    let inner = (
        vertices,
        triangles.into_iter().map(|[a, b, c]| [a, c, b]).collect(),
    );
    joined_mesh(vec![box_mesh([-5.0, -5.0, -5.0], [5.0, 5.0, 5.0]), inner])
}

/// Two disjoint copies of the L-prism, shifted apart in x.
fn two_l_prisms() -> (Vec<[f32; 3]>, Vec<[usize; 3]>) {
    let shifted = |dx: f32| {
        let (vertices, triangles) = l_prism();
        (
            vertices
                .into_iter()
                .map(|[x, y, z]| [x + dx, y, z])
                .collect(),
            triangles,
        )
    };
    joined_mesh(vec![shifted(-6.0), shifted(6.0)])
}

pub(super) fn compare_resaved(name: &str, mesh: (Vec<[f32; 3]>, Vec<[usize; 3]>)) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-repair-resaved-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let fixture = root.join(name);
    fs::write(&fixture, mesh_fixture(mesh)).unwrap();
    let resaved = resaved_by_native(&runner, &root, &fixture);
    compare_input(&resaved, &["--repair", "--slice", "1"], None);
}

#[test]
fn cli_repair_flipped_saved_volume_matches_native() {
    let fixture = materialize("flipped.3mf", &mesh_fixture(flipped_cube()));
    compare_input(&fixture, &["--repair", "--slice", "1"], None);
}

#[path = "cli_repair_sliced/facet_paint.rs"]
mod facet_paint;

fn stock_presets() -> [OsString; 4] {
    let profiles =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../OrcaSlicer/resources/profiles");
    let machine = profiles.join("Snapmaker/machine/Snapmaker U1 (0.4 nozzle).json");
    let process = profiles.join("Snapmaker/process/0.20 Standard @Snapmaker U1 (0.4 nozzle).json");
    let filament = profiles.join("Snapmaker/filament/Generic PETG @U1 0.4 nozzle.json");
    [
        "--load-settings".into(),
        format!("{};{}", machine.display(), process.display()).into(),
        "--load-filaments".into(),
        filament.into_os_string(),
    ]
}

#[test]
fn cli_repair_direct_stl_with_stock_presets_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-repair-direct-stl-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let mut argv: Vec<OsString> = vec!["--debug".into(), "0".into()];
    argv.extend(stock_presets());
    argv.extend(["--repair", "--arrange", "1"].map(OsString::from));
    argv.extend(["--slice", "0", "--outputdir", "out"].map(OsString::from));
    argv.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/parity/cube10.stl")
            .into_os_string(),
    );
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares.status.code(), Some(0), "{root:?}");
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    assert!(
        !gcode(&native_cwd).is_empty() && gcode(&ares_cwd) == gcode(&native_cwd),
        "G-code differs: {root:?}"
    );
}

fn compare(slice_args: &[&str], refusal: bool) {
    if refusal {
        compare_input(
            &materialize("nonconvex.3mf", &mesh_fixture(l_prism())),
            slice_args,
            Some("outward convex"),
        );
    } else {
        compare_input(&tracked_fixture(), slice_args, None);
    }
}

fn materialize(name: &str, bytes: &[u8]) -> PathBuf {
    let root = tempfile::Builder::new()
        .prefix("cli-repair-fixture-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let path = root.join(name);
    fs::write(&path, bytes).unwrap();
    path
}

fn resaved_by_native(runner: &OrcaRunner, root: &Path, fixture: &Path) -> PathBuf {
    let out = root.join("resaved.3mf");
    let argv: Vec<OsString> = vec![
        "--export-3mf".into(),
        out.as_os_str().to_owned(),
        fixture.as_os_str().to_owned(),
    ];
    let result = run(runner.bin(), root, "resave", &argv);
    assert_eq!(result.status.code(), Some(0), "{root:?}");
    out
}

fn compare_input(fixture: &Path, slice_args: &[&str], refusal_reason: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-repair-sliced-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let mut argv: Vec<OsString> = ["--debug", "0"]
        .into_iter()
        .chain(slice_args.iter().copied())
        .chain(["--outputdir", "out"])
        .map(OsString::from)
        .collect();
    argv.push(fixture.as_os_str().to_owned());
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let native = run(runner.bin(), &root, "native", &argv);
    let native_cwd = root.join("native/cwd");
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert!(native_cwd.join("out/plate_1.gcode").exists(), "{root:?}");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();

    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    let ares_cwd = root.join("ares/cwd");
    if let Some(reason) = refusal_reason {
        assert_eq!(ares.status.code(), Some(1), "{root:?}");
        let stderr = String::from_utf8_lossy(&ares.stderr);
        assert!(stderr.contains(reason), "{stderr} at {root:?}");
        assert!(
            !inventory(&ares_cwd)
                .iter()
                .any(|path| path == "out/plate_1.gcode"),
            "{root:?}"
        );
        return;
    }
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    let actual = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert!(
        result_comparison_bytes(&actual) == result_comparison_bytes(&native_report),
        "complete report differs: {root:?}"
    );
    assert!(
        gcode(&ares_cwd) == gcode(&native_cwd),
        "G-code differs: {root:?}"
    );
}
