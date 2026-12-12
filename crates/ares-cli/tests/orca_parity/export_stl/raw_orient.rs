use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

use super::default_placement::{inventory, report};
use super::write_native_presets;
use crate::OrcaRunner;

#[test]
fn cli_top_level_export_stl_raw_orient_1_tower_matches_native() {
    compare_raw_orient(&["Tower"], false, &["--orient", "1", "--arrange", "0"]);
}

#[test]
fn cli_top_level_export_stl_raw_orient_1_cube_matches_native() {
    compare_raw_orient(&["Cube10"], false, &["--orient", "1", "--arrange", "0"]);
}

#[test]
fn cli_top_level_export_stl_raw_orient_1_multi_matches_native() {
    compare_raw_orient(
        &["Tower", "Cube10"],
        false,
        &["--orient", "1", "--arrange", "0"],
    );
}

#[test]
fn cli_top_level_export_stls_raw_orient_1_matches_native() {
    compare_raw_orient(
        &["Tower", "Cube10"],
        true,
        &["--orient", "1", "--arrange", "0"],
    );
}

#[test]
fn cli_top_level_export_stl_raw_orient_1_convert_unit_matches_native() {
    compare_raw_orient(
        &["InchTower"],
        false,
        &["--orient", "1", "--arrange", "0", "--convert-unit"],
    );
}

#[test]
fn cli_top_level_export_stl_raw_orient_2_tower_matches_native() {
    compare_raw_orient(&["Tower"], false, &["--orient", "2", "--arrange", "0"]);
}

#[test]
fn cli_top_level_export_stl_raw_no_orient_tower_matches_native() {
    compare_raw_orient(&["Tower"], false, &["--arrange", "0"]);
}

fn compare_raw_orient(inputs: &[&str], plural: bool, extra: &[&str]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    write_inputs(root);
    let mut expected = Vec::new();
    let mut input_args = Vec::new();
    for (index, name) in inputs.iter().enumerate() {
        input_args.push(format!("../{name}.stl"));
        expected.push(
            Path::new(if plural { "plurals" } else { "report/stl" })
                .join(format!("obj_{}_{name}.stl", index + 1)),
        );
    }
    let label = format!("raw-orient-{}", inputs.join("-"));
    let run = |side: &str, mut command: Command| {
        let dir = root.join(format!("{label}-{side}"));
        fs::create_dir_all(dir.join("tmp")).unwrap();
        command
            .current_dir(&dir)
            .env("TMPDIR", dir.join("tmp"))
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(extra);
        if plural {
            command.args(["--outputdir", "report", "--export-stls", "plurals"]);
        } else {
            command.args(["--outputdir", "report", "--export-stl"]);
        }
        command
            .args([
                "--load-settings",
                "../machine.json;../process.json",
                "--load-filaments",
                "../filament.json",
            ])
            .args(&input_args);
        let (status, stderr) = run_process(&mut command, &dir, side == "native");
        assert_eq!(
            status,
            Some(0),
            "{side}: {}",
            String::from_utf8_lossy(&stderr)
        );
        let files = inventory(&dir);
        (dir, files, stderr)
    };
    let mut orca = Command::new(runner.bin());
    orca.arg("--logfile")
        .arg(root.join(format!("{label}-native.log")));
    let (native, native_files, expected_stderr) = run("native", orca);
    assert_eq!(expected_stderr, b"", "Native stderr");
    if cfg!(target_os = "linux") {
        expected.push("report/result.json".into());
    }
    expected.sort();
    assert_eq!(native_files, expected, "Native inventory");

    let (ares, actual_files, actual_stderr) = run("ares", Command::new(env!("CARGO_BIN_EXE_ares")));
    assert_eq!(actual_stderr, expected_stderr, "stderr");
    assert_eq!(actual_files, expected, "complete file inventory");
    for path in &expected {
        let expected = fs::read(native.join(path)).unwrap();
        let actual = fs::read(ares.join(path)).unwrap();
        if path.ends_with("result.json") {
            assert_eq!(report(&actual), report(&expected), "{path:?}");
        } else {
            assert_eq!(actual.len(), expected.len(), "{path:?}");
            assert_eq!(
                actual.iter().zip(&expected).position(|(a, b)| a != b),
                None,
                "first differing byte in {path:?}"
            );
        }
    }
}

fn write_inputs(dir: &Path) {
    fs::write(dir.join("Tower.stl"), box_stl(10.0, 10.0, 120.0)).unwrap();
    fs::write(dir.join("Cube10.stl"), box_stl(10.0, 10.0, 10.0)).unwrap();
    fs::write(dir.join("InchTower.stl"), box_stl(0.5, 0.5, 6.0)).unwrap();
    write_native_presets(dir);
}

fn box_stl(sx: f32, sy: f32, sz: f32) -> Vec<u8> {
    let o = [0.0, 0.0, 0.0];
    let x = [sx, 0.0, 0.0];
    let y = [0.0, sy, 0.0];
    let z = [0.0, 0.0, sz];
    let xy = [sx, sy, 0.0];
    let xz = [sx, 0.0, sz];
    let yz = [0.0, sy, sz];
    let xyz = [sx, sy, sz];
    let facets: [[[f32; 3]; 3]; 12] = [
        [o, y, xy],
        [o, xy, x],
        [z, xyz, yz],
        [z, xz, xyz],
        [y, yz, xyz],
        [o, z, yz],
        [o, yz, y],
        [x, xy, xyz],
        [x, xyz, xz],
        [o, x, xz],
        [o, xz, z],
        [y, xyz, xy],
    ];
    let mut bytes = Vec::with_capacity(84 + facets.len() * 50);
    bytes.extend_from_slice(&[0u8; 80]);
    bytes.extend_from_slice(&(facets.len() as u32).to_le_bytes());
    for facet in facets {
        bytes.extend_from_slice(&0.0f32.to_le_bytes());
        bytes.extend_from_slice(&0.0f32.to_le_bytes());
        bytes.extend_from_slice(&0.0f32.to_le_bytes());
        for vertex in facet {
            for coordinate in vertex {
                bytes.extend_from_slice(&coordinate.to_le_bytes());
            }
        }
        bytes.extend_from_slice(&0u16.to_le_bytes());
    }
    bytes
}

fn run_process(command: &mut Command, dir: &Path, native: bool) -> (Option<i32>, Vec<u8>) {
    let mut attempt = 1;
    loop {
        fs::create_dir_all(dir.join("report")).unwrap();
        let Output {
            status,
            stdout,
            stderr,
        } = command.output().unwrap();
        fs::write(dir.with_extension("stdout"), stdout).unwrap();
        fs::write(dir.with_extension("stderr"), &stderr).unwrap();
        let cleanup_abort = status.code().is_none()
            && String::from_utf8_lossy(&stderr)
                .ends_with("boost::filesystem::remove: Directory not empty [system:39]: \"3D\"\n");
        if !native || !cleanup_abort || attempt == 5 {
            return (status.code(), stderr);
        }
        let saved = dir.with_file_name(format!(
            "{}-cleanup-abort-{attempt}",
            dir.file_name().unwrap().to_string_lossy()
        ));
        fs::rename(dir, &saved).unwrap();
        for extension in ["stdout", "stderr"] {
            fs::rename(
                dir.with_extension(extension),
                saved.with_extension(extension),
            )
            .unwrap();
        }
        attempt += 1;
    }
}
