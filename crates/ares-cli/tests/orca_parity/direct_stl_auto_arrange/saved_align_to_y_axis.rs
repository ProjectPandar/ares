use std::{ffi::OsString, fs, path::Path, process::Command};

use serde_json::json;

use super::{OrcaRunner, artifacts, presets::SNAPMAKER, run};
use crate::golden::{self, GeneratorKind, normalize_one_generator_line};

#[test]
fn saved_i3_align_off_slice_all() {
    compare_slice("i3", "--align-to-y-axis=0", "0", false);
}

#[test]
fn saved_i3_align_off_slice_one() {
    compare_slice("i3", "--align-to-y-axis=0", "1", false);
}

#[test]
fn saved_i3_align_off_export_3mf() {
    compare_export_3mf("i3", "--align-to-y-axis=0", false);
}

#[test]
fn saved_corexy_align_on_slice_all() {
    compare_slice("corexy", "--align-to-y-axis=1", "0", true);
}

#[test]
fn saved_corexy_align_on_slice_one() {
    compare_slice("corexy", "--align-to-y-axis=1", "1", true);
}

#[test]
fn saved_corexy_align_on_export_3mf() {
    compare_export_3mf("corexy", "--align-to-y-axis=1", true);
}

fn build_saved_project(native_bin: &Path, root: &Path, structure: &str) -> OsString {
    let presets = SNAPMAKER.stage(root, "machine", ("printer_structure", json!(structure)));
    let prism = root.join("notched.stl");
    fs::write(
        &prism,
        include_bytes!("../../../../../tests/parity/direct-stl-allow-rotations/notched-90.stl"),
    )
    .unwrap();
    let cube = root.join("cube.stl");
    fs::write(
        &cube,
        include_bytes!("../../../../../tests/parity/cube10.stl"),
    )
    .unwrap();
    let raw = root.join("raw.3mf");
    let mut argv: Vec<OsString> = presets.into();
    argv.extend([
        "--arrange".into(),
        "0".into(),
        "--export-3mf".into(),
        raw.clone().into_os_string(),
        prism.into_os_string(),
        cube.into_os_string(),
    ]);
    let status = crate::runner::native_command::output(
        Command::new(native_bin).current_dir(root).args(&argv),
    )
    .status;
    assert_eq!(status.code(), Some(0), "export raw.3mf at {root:?}");
    let saved = root.join("saved.3mf");
    let status = crate::runner::native_command::output(
        Command::new(native_bin)
            .current_dir(root)
            .args(["--arrange", "0", "--export-3mf"])
            .arg(&saved)
            .arg(&raw),
    )
    .status;
    assert_eq!(status.code(), Some(0), "export saved.3mf at {root:?}");
    saved.into_os_string()
}

fn compare_slice(structure: &str, flag: &str, selection: &str, aligned: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("saved 3MF Y alignment Native unavailable");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("saved-y-align-{structure}-s{selection}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let saved = build_saved_project(runner.bin(), &root, structure);
    let argv: Vec<OsString> = [
        "--slice",
        selection,
        "--outputdir",
        "out",
        "--arrange",
        "1",
        flag,
    ]
    .into_iter()
    .map(OsString::from)
    .chain([saved])
    .collect();

    let slice = |bin: &Path, engine: &str| {
        let output = run(bin, &root, engine, &argv);
        assert_eq!(output.status.code(), Some(0), "{engine} slice at {root:?}");
        fs::read(root.join(engine).join("cwd/out/plate_1.gcode")).unwrap()
    };
    let native = slice(runner.bin(), "native");
    assert_alignment(&native, aligned, &root);
    let ares = slice(Path::new(env!("CARGO_BIN_EXE_ares")), "ares");
    golden::compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|difference| panic!("{root:?}: {difference}"));
}

fn compare_export_3mf(structure: &str, flag: &str, aligned: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("saved 3MF Y alignment Native unavailable");
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("saved-y-align-{structure}-exp-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let saved = build_saved_project(runner.bin(), &root, structure);
    let argv: Vec<OsString> = ["--arrange", "1", flag, "--export-3mf", "out.3mf"]
        .into_iter()
        .map(OsString::from)
        .chain([saved])
        .collect();

    let native = run(runner.bin(), &root, "native", &argv);
    let actual = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(actual.status.code(), Some(0), "{root:?}");

    let reslice = |name: &str, archive: &Path| {
        let dir = root.join(name);
        let out = dir.join("out");
        fs::create_dir_all(&out).unwrap();
        let output = crate::runner::native_command::output(
            Command::new(runner.bin())
                .current_dir(&dir)
                .args(["--arrange", "0", "--slice", "1", "--outputdir", "out"])
                .arg(archive),
        );
        assert_eq!(output.status.code(), Some(0), "{dir:?}");
        fs::read(out.join("plate_1.gcode")).unwrap()
    };
    let nat_gcode = reslice("reslice-native", &root.join("native/cwd/out.3mf"));
    let ares_gcode = reslice("reslice-ares", &root.join("ares/cwd/out.3mf"));
    assert_alignment(&nat_gcode, aligned, &root);
    assert_eq!(
        normalize_one_generator_line(&ares_gcode, GeneratorKind::Orca).unwrap(),
        normalize_one_generator_line(&nat_gcode, GeneratorKind::Orca).unwrap(),
        "{root:?}"
    );
}

fn assert_alignment(gcode: &[u8], aligned: bool, root: &Path) {
    let polygon = std::str::from_utf8(gcode)
        .unwrap()
        .lines()
        .find(|line| line.starts_with("EXCLUDE_OBJECT_DEFINE NAME=notched.stl_"))
        .and_then(|line| line.split_once(" POLYGON="))
        .map(|(_, polygon)| polygon)
        .expect("notched prism outline in G-code");
    let vertices: Vec<[f64; 2]> = serde_json::from_str(polygon).unwrap();
    let [dx, dy] = vertices
        .windows(2)
        .map(|edge| [edge[1][0] - edge[0][0], edge[1][1] - edge[0][1]])
        .max_by(|[ax, ay], [bx, by]| ax.hypot(*ay).total_cmp(&bx.hypot(*by)))
        .expect("notched prism outline edge");
    assert_eq!(
        dy.abs() > dx.abs(),
        aligned,
        "edge [{dx}, {dy}] at {root:?}"
    );
}
