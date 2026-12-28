use crate::runner::native_command::Command;
use std::process::Output;
use std::{fs, path::Path};

use super::{default_placement::report, write_native_presets};
use crate::OrcaRunner;

/// Closed 24-gon prism of radius 20000 mm generated in-test (no fixture):
/// its arrangement hull has large same-quadrant edges, which drives the
/// convex-NFP edge sort through its widest compare path.
fn prism_stl() -> Vec<u8> {
    const SIDES: usize = 24;
    let ring: Vec<[f32; 3]> = (0..SIDES)
        .map(|i| {
            let angle = 2.0 * std::f64::consts::PI * i as f64 / SIDES as f64;
            [
                (20000.0 * angle.cos()) as f32,
                (20000.0 * angle.sin()) as f32,
                0.0,
            ]
        })
        .collect();
    let top: Vec<[f32; 3]> = ring.iter().map(|p| [p[0], p[1], 10.0]).collect();
    let mut facets: Vec<[[f32; 3]; 3]> = Vec::with_capacity(SIDES * 4);
    for i in 0..SIDES {
        let j = (i + 1) % SIDES;
        facets.push([[0.0, 0.0, 0.0], ring[j], ring[i]]);
        facets.push([[0.0, 0.0, 10.0], top[i], top[j]]);
        facets.push([ring[i], ring[j], top[j]]);
        facets.push([ring[i], top[j], top[i]]);
    }
    let mut bytes = Vec::with_capacity(84 + facets.len() * 50);
    bytes.extend_from_slice(&[0u8; 80]);
    bytes.extend_from_slice(&(facets.len() as u32).to_le_bytes());
    for facet in facets {
        bytes.extend_from_slice(&[0u8; 12]);
        for point in facet {
            bytes.extend(point.into_iter().flat_map(f32::to_le_bytes));
        }
        bytes.extend_from_slice(&[0u8; 2]);
    }
    bytes
}

#[test]
fn export_stl_arranges_large_prism_hull_edges_matches_native() {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = runner.work_dir();
    write_native_presets(root);
    fs::write(root.join("Prism.stl"), prism_stl()).unwrap();
    let exported = "report/stl/obj_1_Prism.stl";
    let run = |side: &str, mut command: Command| {
        let dir = root.join(format!("prism-plain-{side}"));
        fs::create_dir_all(dir.join("report")).unwrap();
        command
            .current_dir(&dir)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .args(["--outputdir", "report", "--export-stl"])
            .args([
                "--load-settings",
                "../machine.json;../process.json",
                "--load-filaments",
                "../filament.json",
                "../Prism.stl",
            ]);
        let Output {
            status,
            stdout,
            stderr,
        } = command.output().unwrap();
        fs::write(dir.join("stdout.log"), &stdout).unwrap();
        fs::write(dir.join("stderr.log"), &stderr).unwrap();
        assert_eq!(
            status.code(),
            Some(0),
            "{side} prism: {}",
            String::from_utf8_lossy(&stderr)
        );
        dir
    };
    let mut native = Command::new(runner.bin());
    native
        .arg("--logfile")
        .arg(root.join("prism-plain-native.log"));
    let native_dir = run("native", native);
    let ares_dir = run("ares", Command::new(env!("CARGO_BIN_EXE_ares")));
    let expected = fs::read(native_dir.join(exported)).unwrap();
    let actual = fs::read(ares_dir.join(exported)).unwrap();
    assert_eq!(actual.len(), expected.len(), "{exported}");
    assert_eq!(
        actual.iter().zip(&expected).position(|(a, b)| a != b),
        None,
        "first differing byte in {exported}"
    );
    if cfg!(target_os = "linux") {
        let result = Path::new("report/result.json");
        assert_eq!(
            report(&fs::read(ares_dir.join(result)).unwrap()),
            report(&fs::read(native_dir.join(result)).unwrap()),
            "result report prism"
        );
    }
}
