#![cfg(target_os = "linux")]

use std::{ffi::OsString, fs, path::Path};

use super::{
    cli_no_check::run,
    direct_stl_slice::{inventory, normalized_gcode},
};
use crate::{artifacts, runner::OrcaRunner};

#[test]
fn assembled_part_zero_extruder_keeps_auto_brim_like_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = tempfile::Builder::new()
        .prefix("assembled-part-brim-")
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep();
    for (name, file) in [
        ("machine.json", "machine.json"),
        ("process.json", "process.json"),
        ("filament.json", "filament.json"),
    ] {
        fs::write(
            root.join(name),
            fs::read(format!(
                "{}/tests/parity/direct-stl-process-compatibility/{file}",
                crate::runner::repo_root().display()
            ))
            .unwrap(),
        )
        .unwrap();
    }
    fs::write(root.join("a100.stl"), box_stl(100.0, 80.0, 60.0)).unwrap();
    fs::write(root.join("b100.stl"), box_stl(60.0, 50.0, 40.0)).unwrap();
    let cases: &[(&str, &[&str])] = &[
        ("single-assemble", &["--assemble", "a100.stl"]),
        ("single-control", &["a100.stl"]),
        (
            "single-assemble-arrange0",
            &["--assemble", "--arrange", "0", "a100.stl"],
        ),
        (
            "single-assemble-arrange1",
            &["--assemble", "--arrange", "1", "a100.stl"],
        ),
        ("two-assemble", &["--assemble", "a100.stl", "b100.stl"]),
        ("two-control", &["a100.stl", "b100.stl"]),
        (
            "two-assemble-arrange0",
            &["--assemble", "--arrange", "0", "a100.stl", "b100.stl"],
        ),
        (
            "two-assemble-arrange1",
            &["--assemble", "--arrange", "1", "a100.stl", "b100.stl"],
        ),
    ];
    for &(name, tail) in cases {
        let case_root = root.join(name);
        fs::create_dir(&case_root).unwrap();
        for entry in fs::read_dir(&root).unwrap() {
            let entry = entry.unwrap();
            if entry.path().is_file() {
                fs::copy(entry.path(), case_root.join(entry.file_name())).unwrap();
            }
        }
        let settings = format!(
            "{};{}",
            case_root.join("machine.json").display(),
            case_root.join("process.json").display()
        );
        let filament = case_root.join("filament.json").into_os_string();
        let mut argv: Vec<OsString> = [
            "--debug".into(),
            "0".into(),
            "--outputdir".into(),
            "out".into(),
            "--slice".into(),
            "1".into(),
            "--load-settings".into(),
            settings.into(),
            "--load-filaments".into(),
            filament,
        ]
        .to_vec();
        for token in tail {
            if token.starts_with("--") || token.bytes().all(|byte| byte.is_ascii_digit()) {
                argv.push((*token).into());
            } else {
                argv.push(case_root.join(token).into_os_string());
            }
        }
        fs::write(
            case_root.join("argv.json"),
            serde_json::to_vec(&argv).unwrap(),
        )
        .unwrap();
        let native = run(runner.bin(), &case_root, "native", &argv);
        let ares = run(
            Path::new(env!("CARGO_BIN_EXE_ares")),
            &case_root,
            "ares",
            &argv,
        );
        assert_eq!(native.status.code(), Some(0), "{name}: {:?}", native.stderr);
        let native_out = case_root.join("native/cwd/out");
        let ares_out = case_root.join("ares/cwd/out");
        assert_eq!(
            inventory(&native_out),
            ["plate_1.gcode", "result.json"],
            "{name}"
        );
        let native_gcode = fs::read(native_out.join("plate_1.gcode")).unwrap();
        let ares_gcode = fs::read(ares_out.join("plate_1.gcode")).unwrap();
        assert!(
            native_gcode
                .windows(11)
                .any(|window| window == b";TYPE:Brim\n"),
            "{name}: Native has no brim"
        );
        assert_eq!(inventory(&ares_out), inventory(&native_out), "{name}");
        assert_eq!(
            ares.status.code(),
            native.status.code(),
            "{name}: {:?}",
            ares.stderr
        );
        assert!(
            report_code(&ares_out) == report_code(&native_out),
            "{name}: result return_code differs"
        );
        assert_eq!(
            normalized_gcode(&ares_out.join("plate_1.gcode")),
            normalized_gcode(&native_out.join("plate_1.gcode")),
            "{name}: normalized gcode differs"
        );
        assert!(
            ares_gcode
                .windows(11)
                .any(|window| window == b";TYPE:Brim\n"),
            "{name}: Ares has no brim"
        );
    }
}

fn box_stl(x: f32, y: f32, z: f32) -> Vec<u8> {
    let vertices = [
        [0.0, 0.0, 0.0],
        [x, 0.0, 0.0],
        [x, y, 0.0],
        [0.0, y, 0.0],
        [0.0, 0.0, z],
        [x, 0.0, z],
        [x, y, z],
        [0.0, y, z],
    ];
    let triangles = [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ];
    let mut bytes = vec![0; 80];
    bytes.extend(12u32.to_le_bytes());
    for [a, b, c] in triangles {
        bytes.extend([0; 12]);
        for vertex in [vertices[a], vertices[b], vertices[c]] {
            for coordinate in vertex {
                bytes.extend(coordinate.to_le_bytes());
            }
        }
        bytes.extend([0; 2]);
    }
    bytes
}

fn report_code(out: &Path) -> Option<i64> {
    serde_json::from_slice::<serde_json::Value>(&fs::read(out.join("result.json")).unwrap())
        .unwrap()
        .get("return_code")
        .and_then(serde_json::Value::as_i64)
}
