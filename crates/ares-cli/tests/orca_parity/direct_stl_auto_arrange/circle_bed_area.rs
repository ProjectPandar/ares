use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use crate::{
    artifacts,
    case_support::cli_no_check::{gcode, inventory, run},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

fn write_binary_box_stl(path: &Path, dims: [f32; 3]) {
    let [w, d, h] = dims;
    let v = [
        [0.0, 0.0, 0.0],
        [w, 0.0, 0.0],
        [w, d, 0.0],
        [0.0, d, 0.0],
        [0.0, 0.0, h],
        [w, 0.0, h],
        [w, d, h],
        [0.0, d, h],
    ];
    let tris = [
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
    let mut bytes = Vec::with_capacity(84 + tris.len() * 50);
    bytes.extend_from_slice(&[0u8; 80]);
    bytes.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for [a, b, c] in tris {
        bytes.extend_from_slice(&[0u8; 12]);
        for idx in [a, b, c] {
            for coord in v[idx] {
                bytes.extend_from_slice(&coord.to_le_bytes());
            }
        }
        bytes.extend_from_slice(&0u16.to_le_bytes());
    }
    fs::write(path, bytes).unwrap();
}

fn prepare_presets(root: &Path, printable_area: &[&str]) -> (PathBuf, PathBuf, PathBuf) {
    let src = repo_root().join("tests/parity/cli-explicit-machine-limits");
    let mut machine: Value =
        serde_json::from_slice(&fs::read(src.join("machine.json")).unwrap()).unwrap();
    machine["printable_area"] = json!(printable_area);
    let machine_path = root.join("machine.json");
    fs::write(&machine_path, serde_json::to_vec_pretty(&machine).unwrap()).unwrap();
    let process_path = root.join("process.json");
    fs::copy(src.join("process.json"), &process_path).unwrap();
    let filament_path = root.join("filament.json");
    fs::copy(src.join("filament.json"), &filament_path).unwrap();
    (machine_path, process_path, filament_path)
}

fn compare_circle_bed_arrange(case: &str, printable_area: &[&str], extra: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("circle-bed-area-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let (machine, process, filament) = prepare_presets(&root, printable_area);
    let boxes = [
        ("arr_box_0.stl", [40.0, 15.0, 6.0]),
        ("arr_box_1.stl", [30.0, 30.0, 8.0]),
        ("arr_box_2.stl", [60.0, 10.0, 5.0]),
        ("arr_box_3.stl", [20.0, 25.0, 10.0]),
    ];
    let mut argv: Vec<OsString> = vec![
        "--slice".into(),
        "1".into(),
        "--outputdir".into(),
        "out".into(),
        "--load-settings".into(),
        format!("{};{}", machine.display(), process.display()).into(),
        "--load-filaments".into(),
        filament.into_os_string(),
        "--arrange".into(),
        "1".into(),
    ];
    argv.extend(extra.iter().map(OsString::from));
    for (name, dims) in boxes {
        let path = root.join(name);
        write_binary_box_stl(&path, dims);
        argv.push(path.into_os_string());
    }
    let native = run(runner.bin(), &root, "native", &argv);
    assert_eq!(
        native.status.code(),
        Some(0),
        "Native failed at {root:?}: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let ares = run(Path::new(env!("CARGO_BIN_EXE_ares")), &root, "ares", &argv);
    assert_eq!(ares.status.code(), native.status.code(), "{root:?}");
    let native_cwd = root.join("native/cwd");
    let ares_cwd = root.join("ares/cwd");
    assert_eq!(inventory(&ares_cwd), inventory(&native_cwd), "{root:?}");
    let native_report = fs::read(native_cwd.join("out/result.json")).unwrap();
    let ares_report = fs::read(ares_cwd.join("out/result.json")).unwrap();
    assert_eq!(
        result_comparison_bytes(&ares_report),
        result_comparison_bytes(&native_report),
        "result.json differs at {root:?}"
    );
    assert!(
        !gcode(&native_cwd).is_empty() && gcode(&ares_cwd) == gcode(&native_cwd),
        "G-code differs at {root:?}"
    );
}

const OCTAGON_BED: &[&str] = &[
    "50x0", "170x0", "220x50", "220x170", "170x220", "50x220", "0x170", "0x50",
];

const DIAMOND_BED: &[&str] = &["110x0", "220x110", "110x220", "0x110"];

#[test]
fn octagonal_circle_bed_arrange_rot0_matches_native() {
    compare_circle_bed_arrange("oct-rot0", OCTAGON_BED, &[]);
}

#[test]
fn octagonal_circle_bed_arrange_rot1_matches_native() {
    compare_circle_bed_arrange("oct-rot1", OCTAGON_BED, &["--allow-rotations=1"]);
}

#[test]
fn diamond_circle_bed_arrange_matches_native() {
    compare_circle_bed_arrange("diamond", DIAMOND_BED, &[]);
}
