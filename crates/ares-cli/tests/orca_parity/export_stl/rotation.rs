#![cfg(target_os = "linux")]

use std::{ffi::OsString, fs, path::Path};

use serde_json::json;

use super::default_placement::{inventory, report};
use crate::{OrcaRunner, artifacts, load_settings_cli::preset_files};

#[test]
fn cli_top_level_export_stl_allow_rotations_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = stage("allow-rotations");
    fs::write(
        root.join("notched-90.stl"),
        include_bytes!("../../../../../tests/parity/direct-stl-allow-rotations/notched-90.stl"),
    )
    .unwrap();
    let presets = small_bed_presets(&root);
    compare(
        &runner,
        &root,
        &presets,
        &root.join("notched-90.stl"),
        &["--allow-rotations"],
    );
}

#[test]
fn cli_top_level_export_stl_forced_arrange_allow_rotations_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = stage("forced-allow-rotations");
    fs::write(
        root.join("notched-90.stl"),
        include_bytes!("../../../../../tests/parity/direct-stl-allow-rotations/notched-90.stl"),
    )
    .unwrap();
    let presets = small_bed_presets(&root);
    compare(
        &runner,
        &root,
        &presets,
        &root.join("notched-90.stl"),
        &["--arrange", "1", "--allow-rotations"],
    );
}

#[test]
fn cli_top_level_export_stl_align_to_y_axis_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = stage("align-to-y-axis");
    fs::write(root.join("long-box.stl"), long_box_stl()).unwrap();
    let presets = preset_args(&root, "BBL", "Bambu Lab X1 Carbon 0.4 nozzle");
    compare(
        &runner,
        &root,
        &presets,
        &root.join("long-box.stl"),
        &["--align-to-y-axis"],
    );
}

#[test]
fn cli_top_level_export_stl_omitted_align_uses_i3_default_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = stage("omitted-align-i3");
    fs::write(root.join("long-box.stl"), long_box_stl()).unwrap();
    let presets = preset_args(&root, "Creality", "Creality Ender-3 0.4 nozzle");
    compare(&runner, &root, &presets, &root.join("long-box.stl"), &[]);
}

fn stage(label: &str) -> std::path::PathBuf {
    tempfile::Builder::new()
        .prefix(&format!("cli-arranged-stl-export-{label}-"))
        .tempdir_in(artifacts::root_from_env().unwrap())
        .unwrap()
        .keep()
}

fn small_bed_presets(root: &Path) -> Vec<OsString> {
    let files = preset_files(root, "Snapmaker", "Snapmaker U1 (0.4 nozzle)");
    let machine = Path::new(&files[0]);
    let mut fields: serde_json::Value =
        serde_json::from_slice(&fs::read(machine).unwrap()).unwrap();
    fields["printable_area"] = json!(["0.5x1", "170.5x1", "170.5x151", "0.5x151"]);
    fs::write(machine, serde_json::to_vec_pretty(&fields).unwrap()).unwrap();
    args_from_files(&files)
}

fn preset_args(root: &Path, vendor: &str, printer: &str) -> Vec<OsString> {
    args_from_files(&preset_files(root, vendor, printer))
}

fn args_from_files(files: &[String]) -> Vec<OsString> {
    vec![
        "--load-settings".into(),
        files[..2].join(";").into(),
        "--load-filaments".into(),
        files[2..].join(";").into(),
    ]
}

fn long_box_stl() -> Vec<u8> {
    let corner = |x: u32, y: u32, z: u32| [x as f32 * 10.0, y as f32 * 10.0, z as f32 * 10.0];
    let [o, x, y, z] = [
        corner(0, 0, 0),
        corner(12, 0, 0),
        corner(0, 2, 0),
        corner(0, 0, 1),
    ];
    let [xy, xz, yz, xyz] = [
        corner(12, 2, 0),
        corner(12, 0, 1),
        corner(0, 2, 1),
        corner(12, 2, 1),
    ];
    let facets: [[[f32; 3]; 3]; 12] = [
        [o, y, xy],
        [o, xy, x],
        [z, xyz, yz],
        [z, xz, xyz],
        [o, x, xz],
        [o, xz, z],
        [y, yz, xyz],
        [y, xyz, xy],
        [o, z, yz],
        [o, yz, y],
        [x, xy, xyz],
        [x, xyz, xz],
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

fn compare(runner: &OrcaRunner, root: &Path, presets: &[OsString], input: &Path, flags: &[&str]) {
    let argv: Vec<OsString> = ["--outputdir", "report", "--export-stl"]
        .into_iter()
        .chain(flags.iter().copied())
        .map(OsString::from)
        .chain(presets.iter().cloned())
        .chain([input.as_os_str().to_owned()])
        .collect();
    let run = |side: &str, bin: &Path| {
        let dir = root.join(side);
        fs::create_dir_all(dir.join("tmp")).unwrap();
        let output = std::process::Command::new(bin)
            .current_dir(&dir)
            .arg("--logfile")
            .arg(root.join(format!("{side}.log")))
            .env("TMPDIR", dir.join("tmp"))
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(&argv)
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "{side}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        (dir, output.stderr)
    };
    let (native, expected_stderr) = run("native", runner.bin());
    let (ares, actual_stderr) = run("ares", Path::new(env!("CARGO_BIN_EXE_ares")));
    assert_eq!(actual_stderr, expected_stderr, "stderr: {root:?}");
    let expected_files = inventory(&native);
    assert_eq!(expected_files.len(), 2, "Native inventory: {root:?}");
    assert_eq!(inventory(&ares), expected_files, "inventory: {root:?}");
    for path in &expected_files {
        let expected = fs::read(native.join(path)).unwrap();
        let actual = fs::read(ares.join(path)).unwrap();
        if path.ends_with("result.json") {
            assert_eq!(report(&actual), report(&expected), "{path:?}");
        } else {
            assert_eq!(actual.len(), expected.len(), "{path:?}: {root:?}");
            assert_eq!(
                actual.iter().zip(&expected).position(|(a, b)| a != b),
                None,
                "first differing byte in {path:?}: {root:?}"
            );
        }
    }
}
