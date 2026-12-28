use std::{
    ffi::OsString,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

use crate::{
    artifacts,
    case_support::cli_no_check::{gcode, inventory, run},
    native_wall_clock::result_comparison_bytes,
    runner::{OrcaRunner, repo_root},
};

const BOX_VERTS: [[f32; 3]; 8] = [
    [0.0, 0.0, 0.0],
    [20.0, 0.0, 0.0],
    [20.0, 20.0, 0.0],
    [0.0, 20.0, 0.0],
    [0.0, 0.0, 10.0],
    [20.0, 0.0, 10.0],
    [20.0, 20.0, 10.0],
    [0.0, 20.0, 10.0],
];

const BOX_TRIS: [[usize; 3]; 12] = [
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

fn write_binary_cube_stl(path: &Path) {
    let mut bytes = Vec::with_capacity(84 + BOX_TRIS.len() * 50);
    bytes.extend_from_slice(&[0u8; 80]);
    bytes.extend_from_slice(&(BOX_TRIS.len() as u32).to_le_bytes());
    for [a, b, c] in BOX_TRIS {
        bytes.extend_from_slice(&[0u8; 12]);
        for idx in [a, b, c] {
            for coord in BOX_VERTS[idx] {
                bytes.extend_from_slice(&coord.to_le_bytes());
            }
        }
        bytes.extend_from_slice(&0u16.to_le_bytes());
    }
    fs::write(path, bytes).unwrap();
}

fn write_open_inverted_obj(path: &Path) {
    let mut text = String::new();
    for [x, y, z] in BOX_VERTS {
        writeln!(text, "v {x} {y} {z}").unwrap();
    }
    for [a, b, c] in &BOX_TRIS[..11] {
        writeln!(text, "f {} {} {}", a + 1, c + 1, b + 1).unwrap();
    }
    fs::write(path, text).unwrap();
}

fn write_open_inverted_amf(path: &Path) {
    let mut xml = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<amf unit=\"millimeter\"><object id=\"0\"><mesh><vertices>",
    );
    for [x, y, z] in BOX_VERTS {
        write!(
            xml,
            "<vertex><coordinates><x>{x}</x><y>{y}</y><z>{z}</z></coordinates></vertex>"
        )
        .unwrap();
    }
    xml.push_str("</vertices><volume>");
    for [a, b, c] in &BOX_TRIS[..11] {
        write!(
            xml,
            "<triangle><v1>{a}</v1><v2>{c}</v2><v3>{b}</v3></triangle>"
        )
        .unwrap();
    }
    xml.push_str("</volume></mesh></object></amf>\n");
    fs::write(path, xml).unwrap();
}

fn preset_args() -> [OsString; 4] {
    let src = repo_root().join("tests/parity/cli-explicit-machine-limits");
    [
        "--load-settings".into(),
        format!(
            "{};{}",
            src.join("machine.json").display(),
            src.join("process.json").display()
        )
        .into(),
        "--load-filaments".into(),
        src.join("filament.json").into_os_string(),
    ]
}

fn compare_repair(case: &str, inputs: &[PathBuf], extra: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix(&format!("cli-repair-non-stl-{case}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let mut argv: Vec<OsString> = vec![
        "--slice".into(),
        "1".into(),
        "--outputdir".into(),
        "out".into(),
    ];
    argv.extend(preset_args());
    argv.push("--repair".into());
    argv.extend(extra.iter().map(OsString::from));
    argv.extend(inputs.iter().map(|path| path.clone().into_os_string()));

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

#[test]
fn cli_repair_open_inverted_obj_matches_native() {
    let root = tempfile::Builder::new()
        .prefix("cli-repair-obj-in-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let obj = root.join("open_inv.obj");
    write_open_inverted_obj(&obj);
    compare_repair("obj", &[obj], &[]);
}

#[test]
fn cli_repair_open_inverted_amf_matches_native() {
    let root = tempfile::Builder::new()
        .prefix("cli-repair-amf-in-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let amf = root.join("open_inv.amf");
    write_open_inverted_amf(&amf);
    compare_repair("amf", &[amf], &[]);
}

#[test]
fn cli_repair_multi_input_stl_and_obj_matches_native() {
    let root = tempfile::Builder::new()
        .prefix("cli-repair-stl-obj-in-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    let stl = root.join("cube.stl");
    let obj = root.join("open_inv.obj");
    write_binary_cube_stl(&stl);
    write_open_inverted_obj(&obj);
    compare_repair("stl-obj", &[stl, obj], &["--arrange", "1"]);
}
