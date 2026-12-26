#![cfg(target_os = "linux")]

use std::{ffi::OsString, fs, path::Path};

use serde_json::{Value, json};

use crate::{
    artifacts,
    case_support::cli_no_check::{gcode, inventory, run},
    native_wall_clock::result_comparison_bytes,
    runner::OrcaRunner,
};

const MACHINE: &[u8] =
    include_bytes!("../../../../../tests/parity/raft-support-precision/machine.json");
const PROCESS: &[u8] =
    include_bytes!("../../../../../tests/parity/raft-support-precision/process.json");
const FILAMENT: &[u8] =
    include_bytes!("../../../../../tests/parity/raft-support-precision/filament.json");

#[test]
fn spiral_vase_above_raft_detects_bottom_and_top_surfaces_on_cube() {
    compare_spiral_raft("cube", &box_stl(10.0, 10.0, 4.0));
}

#[test]
fn spiral_vase_above_raft_detects_bottom_and_top_surfaces_on_pyramid() {
    compare_spiral_raft("pyramid", &pyramid_stl(10.0, 1.1));
}

fn compare_spiral_raft(name: &str, stl: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("spiral-raft-{name}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let machine = root.join("machine.json");
    let process = root.join("process.json");
    let filament = root.join("filament.json");
    let input = root.join(format!("{name}.stl"));
    fs::write(&machine, MACHINE).unwrap();
    fs::write(&filament, FILAMENT).unwrap();
    let mut process_json: Value = serde_json::from_slice(PROCESS).unwrap();
    let settings = process_json.as_object_mut().unwrap();
    settings.insert("spiral_mode".to_owned(), json!("1"));
    settings.insert("wall_loops".to_owned(), json!("1"));
    settings.insert("top_shell_layers".to_owned(), json!("0"));
    settings.insert("bottom_shell_layers".to_owned(), json!("3"));
    settings.insert("sparse_infill_density".to_owned(), json!("0%"));
    settings.insert("raft_layers".to_owned(), json!("2"));
    fs::write(&process, serde_json::to_vec(&process_json).unwrap()).unwrap();
    fs::write(&input, stl).unwrap();

    let argv: Vec<OsString> = [
        "--load-settings".into(),
        format!("{};{}", machine.display(), process.display()).into(),
        "--load-filaments".into(),
        filament.as_os_str().to_os_string(),
        "--slice".into(),
        "0".into(),
        "--outputdir".into(),
        "out".into(),
        input.as_os_str().to_os_string(),
    ]
    .into();
    let native = run(runner.bin(), &root, "native", &argv);
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(native.status.code(), Some(0), "{root:?}");
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    assert_eq!(ares.stderr, native.stderr, "{root:?}");
    assert_eq!(ares.stdout, native.stdout, "{root:?}");

    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert!(
        result_comparison_bytes(&ares_report) == result_comparison_bytes(&native_report),
        "complete report differs: {root:?}"
    );
    let native_gcode = gcode(&native_cwd);
    let ares_gcode = gcode(&ares_cwd);
    assert!(
        std::str::from_utf8(&native_gcode)
            .unwrap()
            .contains(";TYPE:Bottom surface"),
        "fixture must emit a bottom surface above the raft: {root:?}"
    );
    assert!(
        ares_gcode == native_gcode,
        "complete G-code differs: {root:?}"
    );
}

fn box_stl(dx: f32, dy: f32, dz: f32) -> Vec<u8> {
    let v = [
        [0.0, 0.0, 0.0],
        [dx, 0.0, 0.0],
        [dx, dy, 0.0],
        [0.0, dy, 0.0],
        [0.0, 0.0, dz],
        [dx, 0.0, dz],
        [dx, dy, dz],
        [0.0, dy, dz],
    ];
    let faces = [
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
    ];
    let tris: Vec<[[f32; 3]; 3]> = faces.iter().map(|face| face.map(|i| v[i])).collect();
    encode_bin_stl(&tris)
}

fn pyramid_stl(size: f32, height: f32) -> Vec<u8> {
    let p = [
        [0.0, 0.0, 0.0],
        [size, 0.0, 0.0],
        [size, size, 0.0],
        [0.0, size, 0.0],
    ];
    let apex = [size / 2.0, size / 2.0, height];
    let tris = [
        [p[0], p[2], p[1]],
        [p[0], p[3], p[2]],
        [p[0], p[1], apex],
        [p[1], p[2], apex],
        [p[2], p[3], apex],
        [p[3], p[0], apex],
    ];
    encode_bin_stl(&tris)
}

fn encode_bin_stl(tris: &[[[f32; 3]; 3]]) -> Vec<u8> {
    let mut out = vec![0u8; 80];
    out.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for tri in tris {
        out.extend_from_slice(&[0u8; 12]);
        for point in tri {
            for coord in point {
                out.extend_from_slice(&coord.to_le_bytes());
            }
        }
        out.extend_from_slice(&[0u8; 2]);
    }
    out
}
