use crate::runner::native_command::Command;
use std::{
    fs,
    path::{Path, PathBuf},
};

use super::write_native_presets;
use crate::OrcaRunner;

pub(super) type Facet = [[f32; 3]; 3];

pub(super) fn nan_facet() -> Facet {
    let nan = f32::NAN;
    [[nan, 1.0, 1.0], [5.0, 5.0, 5.0], [6.0, 7.0, 8.0]]
}

pub(super) fn with_first(mut facets: Vec<Facet>, first: Facet) -> Vec<Facet> {
    facets.insert(0, first);
    facets
}

pub(super) fn with_extra(mut facets: Vec<Facet>, extra: Facet) -> Vec<Facet> {
    facets.push(extra);
    facets
}

pub(super) fn binary_stl(facets: &[Facet]) -> Vec<u8> {
    let mut bytes = vec![0u8; 80];
    bytes.extend((facets.len() as u32).to_le_bytes());
    for facet in facets {
        bytes.extend([0u8; 12]);
        for point in facet {
            for coordinate in point {
                bytes.extend(coordinate.to_le_bytes());
            }
        }
        bytes.extend([0u8; 2]);
    }
    bytes
}

pub(super) fn ascii_stl(facets: &[Facet]) -> Vec<u8> {
    let mut text = String::from("solid mesh\n");
    for facet in facets {
        text.push_str("facet normal 0 0 0\nouter loop\n");
        for point in facet {
            text.push_str(&format!(
                "vertex {} {} {}\n",
                token(point[0]),
                token(point[1]),
                token(point[2])
            ));
        }
        text.push_str("endloop\nendfacet\n");
    }
    text.push_str("endsolid mesh\n");
    text.into_bytes()
}

pub(super) fn token(value: f32) -> String {
    if value.is_nan() {
        "nan".to_owned()
    } else if value == f32::INFINITY {
        "inf".to_owned()
    } else if value == f32::NEG_INFINITY {
        "-inf".to_owned()
    } else {
        value.to_string()
    }
}
pub(super) fn compare_export(case: &str, input: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = prepare_case(runner.work_dir(), case, input);
    let args = ["--arrange", "0", "--orient", "0", "--export-stl"];
    let expected = run_side(&runner, &root, "native", &args);
    assert_eq!(
        expected.status.code(),
        Some(0),
        "Native {case}: {}",
        String::from_utf8_lossy(&expected.stderr)
    );
    let actual = run_side(&runner, &root, "ares", &args);
    assert_eq!(
        actual.status.code(),
        Some(0),
        "Ares {case}: {}",
        String::from_utf8_lossy(&actual.stderr)
    );
    let expected = fs::read(root.join("native/report/stl/obj_1_model.stl")).unwrap();
    let actual = fs::read(root.join("ares/report/stl/obj_1_model.stl")).unwrap();
    assert_eq!(actual.len(), expected.len(), "{case}");
    let mismatch = actual.iter().zip(&expected).position(|(a, b)| a != b);
    assert_eq!(mismatch, None, "{case}: first differing byte {mismatch:?}");
}

pub(super) fn prepare_case(root: &Path, case: &str, input: &[u8]) -> PathBuf {
    let dir = root.join(case);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("model.stl"), input).unwrap();
    write_native_presets(&dir);
    for side in ["native", "ares"] {
        fs::create_dir_all(dir.join(side).join("report")).unwrap();
    }
    dir
}

pub(super) fn run_side(
    runner: &OrcaRunner,
    root: &Path,
    side: &str,
    args: &[&str],
) -> std::process::Output {
    let dir = root.join(side);
    let bin = if side == "native" {
        runner.bin().as_path()
    } else {
        Path::new(env!("CARGO_BIN_EXE_ares"))
    };
    let mut command = Command::new(bin);
    if side == "native" {
        command
            .arg("--logfile")
            .arg(root.join(format!("{side}.log")));
    }
    command
        .current_dir(&dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .args(args)
        .args([
            "--outputdir",
            "report",
            "--load-settings",
            "../machine.json;../process.json",
            "--load-filaments",
            "../filament.json",
            "../model.stl",
        ])
        .output()
        .unwrap()
}
