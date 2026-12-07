use std::{ffi::OsString, fs, path::Path};

use serde_json::{Value, json};

use super::{OrcaRunner, artifacts, presets::SNAPMAKER, run};
use crate::golden;

#[test]
fn bare_flag_aligns_corexy_stl_footprint_to_y() {
    compare("corexy", Some("--align-to-y-axis"), true);
}

#[test]
fn explicit_false_keeps_corexy_stl_footprint_orientation() {
    compare("corexy", Some("--align-to-y-axis=0"), false);
}

#[test]
fn omission_keeps_corexy_stl_footprint_orientation() {
    compare("corexy", None, false);
}

#[test]
fn bare_flag_aligns_i3_stl_footprint_to_y() {
    compare("i3", Some("--align-to-y-axis"), true);
}

#[test]
fn explicit_false_overrides_i3_y_alignment() {
    compare("i3", Some("--align-to-y-axis=0"), false);
}

#[test]
fn omission_uses_i3_y_alignment() {
    compare("i3", None, true);
}

fn compare(structure: &str, flag: Option<&str>, aligned: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        crate::native_environment::skipped("direct STL Y alignment Native unavailable");
        return;
    };
    let mode = match flag {
        None => "omitted",
        Some("--align-to-y-axis") => "on",
        Some(_) => "off",
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("direct-stl-y-alignment-{structure}-{mode}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = SNAPMAKER.stage(&root, "machine", ("printer_structure", json!(structure)));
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
    let argv: Vec<OsString> = ["--slice", "1", "--outputdir", "out", "--arrange", "1"]
        .into_iter()
        .chain(flag)
        .map(OsString::from)
        .chain(presets)
        .chain([prism.into_os_string(), cube.into_os_string()])
        .collect();
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let native = slice(runner.bin(), &root, "native", &argv);
    let [dx, dy] = prism_long_edge(&native);
    assert_eq!(
        dy.abs() > dx.abs(),
        aligned,
        "edge [{dx}, {dy}] at {root:?}"
    );
    let ares = slice(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    golden::compare_ordered_bytes_generator_only(&native, &ares)
        .unwrap_or_else(|difference| panic!("{root:?}: {difference}"));
}

fn slice(bin: &Path, root: &Path, engine: &str, argv: &[OsString]) -> Vec<u8> {
    let output = run(bin, root, engine, argv);
    let out = root.join(engine).join("cwd/out");
    assert_eq!(
        output.status.code(),
        Some(0),
        "{engine} slice at {out:?}: {}",
        String::from_utf8_lossy(&output.stderr),
    );
    let report: Value =
        serde_json::from_slice(&fs::read(out.join("result.json")).unwrap()).unwrap();
    assert_eq!(report["return_code"], 0, "{engine} result at {out:?}");
    assert_eq!(report["plate_index"], 1, "{engine} plate at {out:?}");
    fs::read(out.join("plate_1.gcode")).unwrap()
}

fn prism_long_edge(gcode: &[u8]) -> [f64; 2] {
    let polygon = std::str::from_utf8(gcode)
        .unwrap()
        .lines()
        .find(|line| line.starts_with("EXCLUDE_OBJECT_DEFINE NAME=notched.stl_"))
        .and_then(|line| line.split_once(" POLYGON="))
        .map(|(_, polygon)| polygon)
        .expect("notched prism outline in G-code");
    let vertices: Vec<[f64; 2]> = serde_json::from_str(polygon).unwrap();
    vertices
        .windows(2)
        .map(|edge| [edge[1][0] - edge[0][0], edge[1][1] - edge[0][1]])
        .max_by(|[ax, ay], [bx, by]| ax.hypot(*ay).total_cmp(&bx.hypot(*by)))
        .expect("notched prism outline edge")
}
