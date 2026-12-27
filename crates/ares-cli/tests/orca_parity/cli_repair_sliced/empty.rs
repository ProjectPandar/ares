use std::{ffi::OsString, fs, path::Path};

use ares_core::{CliPresetProject, SliceError, SlicerContext};

use super::{
    OrcaRunner, artifacts, contacts::slice_plate, inventory, resaved_by_native,
    result_comparison_bytes, run,
};

#[path = "empty/saved_exports.rs"]
mod saved_exports;

#[test]
fn cli_repair_sliced_empty_stl_volume_reaches_layer_check() {
    compare("duplicate-minimal.stl");
}

#[test]
fn cli_repair_sliced_empty_duplicate_volume_reaches_layer_check() {
    compare("duplicate-original.3mf");
}

#[test]
fn cli_repair_sliced_empty_mirrored_volume_reaches_layer_check() {
    compare("mirror-minimal.3mf");
}

#[test]
fn cli_hull_admission_empty_before_slicing() {
    compare_admission("duplicate-minimal.3mf", false, -50);
}

#[test]
fn cli_hull_admission_empty_after_repair() {
    compare_admission("duplicate-minimal.3mf", true, -50);
}

#[test]
fn cli_hull_admission_nonempty_with_matching_mesh_bounds() {
    compare_admission("duplicate-original.3mf", false, -100);
}

#[test]
fn cli_hull_admission_nonempty_after_repair() {
    compare_admission("duplicate-original.3mf", true, -100);
}

fn compare_admission(name: &str, repair: bool, code: i32) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-hull-admission-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/arrange-hull")
        .join(name);
    let saved = resaved_by_native(&runner, &root, &source);
    let mut args = vec![OsString::from("--debug"), "0".into()];
    if repair {
        args.push("--repair".into());
    }
    args.extend(["--slice", "1", "--outputdir", "out"].map(OsString::from));
    args.push(saved.into_os_string());
    let native = run(runner.bin(), &root, "native", &args);
    let cli = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);
    let expected = root.join("native/cwd");
    let actual = root.join("ares/cwd");
    let report = fs::read(expected.join("out/result.json")).unwrap();
    let result: serde_json::Value = serde_json::from_slice(&report).unwrap();
    assert_eq!(result["return_code"], code, "{root:?}");
    assert_eq!(native.status.code(), Some(256 + code), "{root:?}");
    assert_eq!(cli.status.code(), native.status.code(), "{root:?}");
    assert_eq!(inventory(&expected), ["out/", "out/result.json"]);
    assert_eq!(inventory(&actual), inventory(&expected));
    assert_eq!(cli.stdout, native.stdout);
    assert_eq!(
        result_comparison_bytes(&fs::read(actual.join("out/result.json")).unwrap()),
        result_comparison_bytes(&report),
    );
    if code == -50 {
        assert!(native.stderr.is_empty());
        assert_eq!(cli.stderr, native.stderr);
    } else {
        assert!(cli.stderr.starts_with(b"No layers were detected."));
        compare_stderr(&native.stderr, &cli.stderr);
    }
}

fn compare(name: &str) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("cli-repair-empty-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let saved = save_fixture(&runner, &root, name);
    let mut args = vec![
        OsString::from("--debug"),
        "0".into(),
        "--slice".into(),
        "1".into(),
        "--outputdir".into(),
        "out".into(),
        saved.as_os_str().to_owned(),
    ];
    let control = run(runner.bin(), &root, "control", &args);
    args.insert(0, "--repair".into());
    let native = run(runner.bin(), &root, "native", &args);
    assert_eq!(native.status.code(), Some(156), "{root:?}");
    assert_eq!(control.status.code(), native.status.code(), "{root:?}");
    assert_eq!(control.stderr, native.stderr, "{root:?}");
    let cli = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &args);
    let api = slice_repaired(&fs::read(&saved).unwrap()).unwrap_err();
    fs::write(root.join("api-error.txt"), format!("{api:?}")).unwrap();
    assert_eq!(
        cli.status.code(),
        native.status.code(),
        "{api:?} at {root:?}"
    );
    assert_eq!(cli.stdout, native.stdout);
    let actual = root.join("ares/cwd");
    let expected = root.join("native/cwd");
    assert_eq!(inventory(&expected), ["out/", "out/result.json"]);
    assert_eq!(inventory(&actual), inventory(&expected));
    let report = fs::read(expected.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&fs::read(actual.join("out/result.json")).unwrap()),
        result_comparison_bytes(&report),
    );
    let report: serde_json::Value = serde_json::from_slice(&report).unwrap();
    let SliceError::Slicing {
        message,
        plate_index,
        layer_height,
        wall_loops,
        sparse_infill_density,
        export_started: _,
    } = api
    else {
        panic!("expected a slicing error at {root:?}, got {api:?}");
    };
    assert_eq!(report["return_code"], -100);
    assert_eq!(report["plate_index"], plate_index);
    assert_eq!(report["layer_height"], layer_height);
    assert_eq!(report["wall_loops"], wall_loops);
    assert_eq!(report["sparse_infill_density"], sparse_infill_density);
    assert_eq!(cli.stderr, format!("{message}\n").as_bytes());
    compare_stderr(&native.stderr, &cli.stderr);
}

fn compare_stderr(native: &[u8], actual: &[u8]) {
    // Native also logs hull precision warnings during import, even without repair.
    let hull = native
        .strip_suffix(actual)
        .expect("failure diagnostic differs");
    let hull = std::str::from_utf8(hull).unwrap();
    assert_eq!(hull.matches("Qhull messages at ~Qhull()").count(), 2);
    assert!(hull.starts_with("\nQhull messages at ~Qhull()\nQH7089"));
    let (first, second) = hull.split_at(hull.len() / 2);
    assert_eq!(first, second);
}

fn slice_repaired(input: &[u8]) -> Result<Vec<u8>, SliceError> {
    let context = SlicerContext::new(0).with_cli_load_placement(true);
    let mut project = CliPresetProject::admit(input.to_vec(), &context, "model.3mf")?;
    let original = project.project().unwrap().objects()[0].volumes()[0]
        .mesh()
        .clone();
    project.repair_volumes()?;
    let retained = project.project().unwrap().objects()[0].volumes()[0].mesh();
    assert_eq!(retained, &original);
    assert!(std::ptr::eq(retained.vertices(), original.vertices()));
    assert!(std::ptr::eq(retained.triangles(), original.triangles()));
    slice_plate(project, context)
}

fn save_fixture(runner: &OrcaRunner, root: &Path, name: &str) -> std::path::PathBuf {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/parity/arrange-hull")
        .join(name);
    if !name.ends_with(".stl") {
        return resaved_by_native(runner, root, &fixture);
    }
    let out = root.join("resaved.3mf");
    let mut args = super::stock_presets().to_vec();
    args.extend([
        "--arrange".into(),
        "1".into(),
        "--export-3mf".into(),
        out.as_os_str().to_owned(),
        fixture.as_os_str().to_owned(),
    ]);
    let result = run(runner.bin(), root, "resave", &args);
    assert!(result.status.success(), "{root:?}");
    out
}
