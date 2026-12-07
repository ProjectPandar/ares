use std::{ffi::OsString, fmt::Write, fs, path::Path};

use serde_json::{Value, json};

use super::super::{
    cli_no_check::run,
    direct_stl_slice::{inventory, normalized_gcode, normalized_report},
};
use crate::{artifacts, load_settings_cli::preset_files, runner::OrcaRunner};

#[test]
fn cli_direct_stl_omitted_orient_keeps_the_pose_like_native() {
    compare(None);
}

#[test]
fn cli_direct_stl_orient_zero_keeps_the_pose_like_native() {
    compare(Some("0"));
}

#[test]
fn cli_direct_stl_orient_one_changes_the_pose_like_native() {
    compare(Some("1"));
}

fn compare(orient: Option<&str>) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!(
            "direct-stl-orient-{}-",
            orient.unwrap_or("omitted")
        ))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = preset_files(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    let mut machine: Value = serde_json::from_slice(&fs::read(&presets[0]).unwrap()).unwrap();
    machine["printable_area"] = json!(["-110x-110", "110x-110", "110x110", "-110x110"]);
    fs::write(&presets[0], serde_json::to_vec_pretty(&machine).unwrap()).unwrap();
    let input = root.join("fresh.stl");
    fs::write(&input, tetrahedron_stl()).unwrap();
    let settings = presets[..2].join(";");
    let argv = arguments(orient, &settings, &presets[2], &input);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let (native_gcode, native_report) = native_output(runner.bin(), &root, "native", &argv);
    if let Some(value) = orient {
        let control_argv = arguments(None, &settings, &presets[2], &input);
        let (control_gcode, control_report) =
            native_output(runner.bin(), &root, "native-omitted", &control_argv);
        assert_eq!(
            native_gcode == control_gcode,
            value == "0",
            "Native orientation effect differs for --orient {value}: {root:?}"
        );
        if value == "0" {
            assert_eq!(native_report, control_report, "Native --orient 0: {root:?}");
        }
    }
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares.status.code(), Some(0), "Ares {orient:?}: {root:?}");
    let out = root.join("ares/cwd/out");
    assert_eq!(
        inventory(&out),
        ["plate_1.gcode", "result.json"],
        "{root:?}"
    );
    assert_eq!(normalized_report(&out), native_report, "{root:?}");
    assert!(
        normalized_gcode(&out.join("plate_1.gcode")) == native_gcode,
        "complete ordered G-code differs: {root:?}"
    );
}

fn native_output(bin: &Path, root: &Path, engine: &str, argv: &[OsString]) -> (Vec<u8>, Value) {
    let native = run(bin, root, engine, argv);
    assert_eq!(native.status.code(), Some(0), "{engine}: {root:?}");
    let out = root.join(engine).join("cwd/out");
    assert_eq!(
        inventory(&out),
        ["plate_1.gcode", "result.json"],
        "{root:?}"
    );
    let report = normalized_report(&out);
    assert_eq!(report["return_code"], 0, "{engine}: {root:?}");
    (normalized_gcode(&out.join("plate_1.gcode")), report)
}

fn arguments(orient: Option<&str>, settings: &str, filament: &str, input: &Path) -> Vec<OsString> {
    let mut args = Vec::new();
    if let Some(value) = orient {
        args.extend(["--orient", value].map(OsString::from));
    }
    args.extend(
        [
            "--slice",
            "0",
            "--arrange",
            "0",
            "--outputdir",
            "out",
            "--load-settings",
            settings,
            "--load-filaments",
            filament,
        ]
        .map(OsString::from),
    );
    args.push(input.into());
    args
}

fn tetrahedron_stl() -> String {
    let vertices = [[0, 0, 0], [11, 0, 0], [1, 7, 0], [2, 1, 17]];
    let mut stl = String::from("solid asymmetric\n");
    for face in [[0, 2, 1], [0, 1, 3], [1, 2, 3], [2, 0, 3]] {
        stl.push_str("facet normal 0 0 0\nouter loop\n");
        for index in face {
            let [x, y, z] = vertices[index];
            writeln!(stl, "vertex {x} {y} {z}").unwrap();
        }
        stl.push_str("endloop\nendfacet\n");
    }
    stl.push_str("endsolid asymmetric\n");
    stl
}
