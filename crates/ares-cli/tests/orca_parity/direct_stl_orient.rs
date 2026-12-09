use std::{
    ffi::OsString,
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use super::super::{
    cli_no_check::run,
    direct_stl_slice::{inventory, normalized_gcode, normalized_report},
};
use crate::{artifacts, load_settings_cli::preset_files, runner::OrcaRunner};

type Tetrahedron = [[i32; 3]; 4];

pub(super) const FIRST: Tetrahedron = [[0, 0, 0], [11, 0, 0], [1, 7, 0], [2, 1, 17]];
const SECOND: Tetrahedron = [[0, 0, 0], [13, 0, 0], [1, 9, 0], [3, 2, 24]];
const SINGLE: &[(&str, Tetrahedron)] = &[("fresh.stl", FIRST)];
pub(super) const PAIR: &[(&str, Tetrahedron)] = &[("first.stl", FIRST), ("second.stl", SECOND)];

#[test]
fn cli_direct_stl_omitted_orient_keeps_the_pose_like_native() {
    compare(None, SINGLE);
}

#[test]
fn cli_direct_stl_orient_zero_keeps_the_pose_like_native() {
    compare(Some("0"), SINGLE);
}

#[test]
fn cli_direct_stl_orient_one_changes_the_pose_like_native() {
    compare(Some("1"), SINGLE);
}

#[test]
fn cli_direct_stl_two_inputs_omitted_orient_matches_native() {
    compare(None, PAIR);
}

#[test]
fn cli_direct_stl_two_inputs_orient_zero_matches_native() {
    compare(Some("0"), PAIR);
}

#[test]
fn cli_direct_stl_two_inputs_orient_one_orients_both_objects_like_native() {
    compare(Some("1"), PAIR);
}

fn compare(orient: Option<&str>, models: &[(&str, Tetrahedron)]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let two_inputs = models.len() == 2;
    let prefix = if two_inputs {
        "direct-two-stl-orient"
    } else {
        "direct-stl-orient"
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("{prefix}-{}-", orient.unwrap_or("omitted")))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let presets = preset_files(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    if !two_inputs {
        let mut machine: Value = serde_json::from_slice(&fs::read(&presets[0]).unwrap()).unwrap();
        machine["printable_area"] = json!(["-110x-110", "110x-110", "110x110", "-110x110"]);
        fs::write(&presets[0], serde_json::to_vec_pretty(&machine).unwrap()).unwrap();
    }
    let inputs: Vec<_> = models
        .iter()
        .map(|(name, vertices)| {
            let input = root.join(name);
            fs::write(&input, tetrahedron_stl(*vertices)).unwrap();
            input
        })
        .collect();
    let settings = presets[..2].join(";");
    let argv = arguments(orient, &settings, &presets[2], &inputs);
    fs::write(root.join("argv.json"), serde_json::to_vec(&argv).unwrap()).unwrap();

    let (native_gcode, native_report) = native_output(runner.bin(), &root, "native", &argv);
    if let Some(value) = orient {
        let control_argv = arguments(None, &settings, &presets[2], &inputs);
        let (control_gcode, control_report) =
            native_output(runner.bin(), &root, "native-omitted", &control_argv);
        assert_eq!(
            native_gcode == control_gcode,
            value == "0",
            "Native orientation effect differs for --orient {value}: {root:?}"
        );
        if value == "0" {
            assert_eq!(native_report, control_report, "Native --orient 0: {root:?}");
        } else if two_inputs {
            for (name, _) in models {
                assert!(
                    highest_printed_layer(&native_gcode, name)
                        < highest_printed_layer(&control_gcode, name),
                    "Native --orient 1 did not lower the highest layer of {name}: {root:?}"
                );
            }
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

fn highest_printed_layer(gcode: &[u8], name: &str) -> f64 {
    let object_marker = format!("; printing object {name} id:");
    let mut z = None;
    std::str::from_utf8(gcode)
        .unwrap()
        .lines()
        .filter_map(|line| {
            if let Some(height) = line.strip_prefix(";Z:") {
                z = Some(height.parse::<f64>().unwrap());
            }
            line.starts_with(&object_marker).then(|| z.unwrap())
        })
        .max_by(f64::total_cmp)
        .unwrap_or_else(|| panic!("Native G-code has no printed layers for {name}"))
}

fn arguments(
    orient: Option<&str>,
    settings: &str,
    filament: &str,
    inputs: &[PathBuf],
) -> Vec<OsString> {
    let mut args = Vec::new();
    if let Some(value) = orient {
        args.extend(["--orient", value].map(OsString::from));
    }
    args.extend(
        [
            "--slice",
            "0",
            "--arrange",
            if inputs.len() == 2 { "1" } else { "0" },
            "--outputdir",
            "out",
            "--load-settings",
            settings,
            "--load-filaments",
            filament,
        ]
        .map(OsString::from),
    );
    args.extend(inputs.iter().map(|path| path.as_os_str().to_owned()));
    args
}

pub(super) fn tetrahedron_stl(vertices: Tetrahedron) -> String {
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
