use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use super::{synthetic_stl, write_native_presets};
use crate::OrcaRunner;

#[test]
fn cli_top_level_export_stl_default_placement_single_stl_matches_native() {
    compare_default_placement(&["Zed"], &[]);
}

#[test]
fn cli_top_level_export_stl_default_placement_two_stls_matches_native() {
    compare_default_placement(&["Zed", "Aye"], &[]);
}

#[test]
fn cli_top_level_export_stl_auto_arrange_matches_native() {
    compare_default_placement(&["Zed"], &["--arrange", "2"]);
}

#[test]
fn cli_top_level_export_stl_forced_arrange_matches_native() {
    compare_default_placement(&["Zed"], &["--arrange", "1"]);
}

#[test]
fn cli_top_level_export_stl_orient_1_matches_native() {
    compare_default_placement(&["Tower"], &["--orient", "1"]);
}

#[test]
fn cli_top_level_export_stl_orient_1_forced_arrange_matches_native() {
    compare_default_placement(&["Tower"], &["--orient", "1", "--arrange", "1"]);
}

#[test]
fn cli_top_level_export_stl_orient_1_two_stls_matches_native() {
    compare_default_placement(&["Tower", "Zed"], &["--orient", "1"]);
}

#[test]
fn cli_top_level_export_stl_orient_2_matches_native() {
    compare_default_placement(&["Tower"], &["--orient", "2"]);
}

#[test]
fn cli_top_level_export_stl_orient_2_lying_matches_native() {
    compare_default_placement(&["Lying"], &["--orient", "2"]);
}

#[test]
fn cli_top_level_export_stl_orient_0_matches_native() {
    compare_default_placement(&["Tower"], &["--orient", "0"]);
}

#[test]
fn cli_top_level_export_stl_orient_1_convert_unit_matches_native() {
    compare_default_placement(&["InchTower"], &["--orient", "1", "--convert-unit"]);
}

#[test]
fn cli_top_level_export_stl_orient_2_convert_unit_matches_native() {
    compare_default_placement(&["InchTower"], &["--orient", "2", "--convert-unit"]);
}

#[test]
fn cli_top_level_export_stl_convert_unit_inch_tower_matches_native() {
    compare_default_placement(&["InchTower"], &["--convert-unit"]);
}

#[test]
fn cli_top_level_export_stl_arranged_convert_unit_inch_and_meter_matches_native() {
    compare_default_placement(&["Inch", "Meter"], &["--convert-unit"]);
}

#[test]
fn cli_top_level_export_stl_arranged_convert_unit_inch_and_cube_matches_native() {
    compare_default_placement(&["Inch", "Cube10"], &["--convert-unit"]);
}

#[test]
fn cli_top_level_export_stl_arranged_convert_unit_meter_and_cube_matches_native() {
    compare_default_placement(&["Meter", "Cube10"], &["--convert-unit"]);
}

#[test]
fn cli_top_level_export_stl_arranged_orient_convert_unit_inch_tower_and_meter_matches_native() {
    compare_default_placement(
        &["InchTower", "Meter"],
        &["--orient", "1", "--convert-unit"],
    );
}

#[test]
fn cli_top_level_export_stls_arranged_convert_unit_inch_and_meter_matches_native() {
    compare_arranged_export(&["Inch", "Meter"], &["--convert-unit"], true);
}

#[test]
fn cli_top_level_export_stls_default_placement_two_stls_matches_native() {
    compare_arranged_export(&["Zed", "Aye"], &[], true);
}

#[test]
fn cli_top_level_export_stls_forced_arrange_matches_native() {
    compare_arranged_export(&["Zed", "Aye"], &["--arrange", "1"], true);
}

#[test]
fn cli_top_level_export_stls_orient_1_matches_native() {
    compare_arranged_export(&["Tower", "Zed"], &["--orient", "1"], true);
}

#[test]
fn cli_top_level_export_stls_orient_2_matches_native() {
    compare_arranged_export(&["Tower", "Zed"], &["--orient", "2"], true);
}

#[test]
fn cli_top_level_export_stls_convert_unit_matches_native() {
    compare_arranged_export(&["InchTower", "Zed"], &["--convert-unit"], true);
}

#[test]
fn cli_top_level_export_stls_arrange_0_matches_native() {
    compare_arranged_export(&["Zed", "Aye"], &["--arrange", "0"], true);
}

fn compare_default_placement(inputs: &[&str], extra_args: &[&str]) {
    compare_arranged_export(inputs, extra_args, false);
}

fn compare_arranged_export(inputs: &[&str], extra_args: &[&str], plural: bool) {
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
            Path::new(if plural {
                "report/plurals"
            } else {
                "report/stl"
            })
            .join(format!("obj_{}_{name}.stl", index + 1)),
        );
    }
    let run = |side: &str, mut command: Command| {
        let dir = root.join(format!("default-placement-{side}"));
        fs::create_dir_all(dir.join("tmp")).unwrap();
        command
            .current_dir(&dir)
            .env("TMPDIR", dir.join("tmp"))
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(extra_args);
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
        .arg(root.join("default-placement-native.log"));
    let (native, expected_files, expected_stderr) = run("native", orca);
    assert_eq!(expected_stderr, b"", "Native stderr");
    if cfg!(target_os = "linux") {
        expected.push("report/result.json".into());
    }
    // The arranged export orders objects by the arranged model, not by
    // argv order; the Native run's own inventory is the golden inventory.
    assert_eq!(expected_files.len(), expected.len(), "Native inventory");
    if cfg!(target_os = "linux") {
        assert!(
            expected_files.contains(&PathBuf::from("report/result.json")),
            "Native inventory"
        );
    }

    let (ares, actual_files, actual_stderr) = run("ares", Command::new(env!("CARGO_BIN_EXE_ares")));
    assert_eq!(actual_stderr, expected_stderr, "stderr");
    assert_eq!(actual_files, expected_files, "complete file inventory");
    for path in &expected_files {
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
    let mut stl = synthetic_stl();
    fs::write(dir.join("Zed.stl"), &stl).unwrap();
    let (facets, _) = stl[84..].as_chunks_mut::<50>();
    for facet in facets {
        for x in [12, 24, 36] {
            let value = f32::from_le_bytes(facet[x..x + 4].try_into().unwrap());
            facet[x..x + 4].copy_from_slice(&(value * 2.0 + 24.0).to_le_bytes());
        }
    }
    fs::write(dir.join("Aye.stl"), stl).unwrap();
    fs::write(dir.join("Tower.stl"), box_stl(10.0, 10.0, 120.0)).unwrap();
    fs::write(dir.join("InchTower.stl"), box_stl(0.5, 0.5, 6.0)).unwrap();
    fs::write(dir.join("Inch.stl"), box_stl(1.0, 1.0, 1.0)).unwrap();
    fs::write(dir.join("Meter.stl"), box_stl(0.1, 0.1, 0.1)).unwrap();
    fs::write(dir.join("Cube10.stl"), box_stl(10.0, 10.0, 10.0)).unwrap();
    fs::write(dir.join("Lying.stl"), box_stl(10.0, 120.0, 10.0)).unwrap();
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

pub(super) fn inventory(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut dirs = vec![root.to_owned()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                dirs.push(entry.path());
            } else {
                files.push(entry.path().strip_prefix(root).unwrap().to_owned());
            }
        }
    }
    files.retain(|path| !path.starts_with("tmp"));
    files.sort();
    files
}

pub(super) fn report(bytes: &[u8]) -> serde_json::Value {
    let mut report: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    for time in ["prepare_time", "export_time"] {
        assert!(report[time].is_u64(), "expected an unsigned {time}");
        report[time] = 0.into();
    }
    report
}
