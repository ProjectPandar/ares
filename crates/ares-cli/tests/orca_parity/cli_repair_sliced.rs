use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use super::cli_no_check::{gcode, inventory, run};
use crate::{artifacts, native_wall_clock::result_comparison_bytes, runner::OrcaRunner};

const MODEL_MEMBER: &str = "3D/Objects/cube10.stl_1.model";

fn tracked_fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/parity/orca_cli_ender3.3mf")
}

#[path = "cli_repair_sliced/meshes.rs"]
mod meshes;

use meshes::{
    U_POLYGON, corner_pushed_cube, flipped_cube, folded_cube, l_prism, mesh_fixture, prism,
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

fn compare_resaved(name: &str, mesh: (Vec<[f32; 3]>, Vec<[usize; 3]>)) {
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
    let profiles =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../OrcaSlicer/resources/profiles");
    let machine = profiles.join("Snapmaker/machine/Snapmaker U1 (0.4 nozzle).json");
    let process = profiles.join("Snapmaker/process/0.20 Standard @Snapmaker U1 (0.4 nozzle).json");
    let filament = profiles.join("Snapmaker/filament/Generic PETG @U1 0.4 nozzle.json");
    let mut argv: Vec<OsString> = [
        "--debug".into(),
        "0".into(),
        "--load-settings".into(),
        format!("{};{}", machine.display(), process.display()).into(),
        "--load-filaments".into(),
        filament.into_os_string(),
        "--repair".into(),
        "--arrange".into(),
        "1".into(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
    ]
    .to_vec();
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
