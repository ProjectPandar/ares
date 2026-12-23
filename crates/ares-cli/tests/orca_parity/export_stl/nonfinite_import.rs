use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use super::write_native_presets;
use crate::OrcaRunner;

type Facet = [[f32; 3]; 3];

#[test]
fn nonfinite_binary_nan_placeholder_positions_match_native() {
    let nan = nan_facet();
    let boxed = box_facets();
    let first = with_first(boxed.clone(), nan);
    let mut replaced = boxed.clone();
    replaced[5] = nan;
    let mut extra = boxed;
    extra.push(nan);
    for (case, facets) in [
        ("nan-first", first),
        ("nan-replaced", replaced),
        ("nan-extra", extra),
    ] {
        compare_export(case, &binary_stl(&facets), false);
    }
}

#[test]
fn nonfinite_binary_infinite_facets_match_native() {
    let mut boxed = box_facets();
    boxed.push(inf_facet());
    compare_export("inf-extra", &binary_stl(&boxed), false);

    let mut open = box_facets();
    open.pop();
    open.push(inf_facet());
    compare_export("inf-open", &binary_stl(&open), false);
}

#[test]
fn nonfinite_ascii_nan_inf_facets_match_native() {
    let boxed = box_facets();
    compare_ascii_export("ascii-nan-extra", &with_extra(boxed.clone(), nan_facet()));
    compare_ascii_export("ascii-nan-first", &with_first(boxed.clone(), nan_facet()));
    compare_ascii_export("ascii-inf-extra", &with_extra(boxed, inf_facet()));
}

#[test]
fn nonfinite_ascii_infinite_facet_removed_slice_matches_native() {
    let mut facets = box_facets();
    facets.push(inf_facet());
    let input = ascii_stl(&facets);
    compare_slice("slice-inf-extra", &input);
}

#[test]
fn nonfinite_surviving_infinite_vertex_is_refused_typed() {
    let input = overflow_ascii_stl();
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = prepare_case(runner.work_dir(), "overflow-terminal", &input);
    let native = run_side(
        &runner,
        &root,
        "native",
        &["--arrange", "1", "--slice", "0"],
    );
    assert_eq!(
        native.status.code(),
        Some(206),
        "Native overflow outcome changed: {}",
        String::from_utf8_lossy(&native.stderr)
    );
    let error = ares_core::ImportedStl::read(&input, "model.stl").unwrap_err();
    assert!(
        error.to_string().contains("non-finite"),
        "expected typed non-finite refusal, got {error}"
    );
}

fn compare_ascii_export(case: &str, facets: &[Facet]) {
    compare_export(case, &ascii_stl(facets), false);
}

fn compare_export(case: &str, input: &[u8], convert_unit: bool) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = prepare_case(runner.work_dir(), case, input);
    let mut args = vec!["--arrange", "0", "--orient", "0"];
    if convert_unit {
        args.push("--convert-unit");
    }
    args.push("--export-stl");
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

fn compare_slice(case: &str, input: &[u8]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = prepare_case(runner.work_dir(), case, input);
    let args = ["--arrange", "1", "--slice", "0"];
    let native = run_side(&runner, &root, "native", &args);
    let ares = run_side(&runner, &root, "ares", &args);
    assert_eq!(native.status.code(), Some(0), "{case} native");
    assert_eq!(ares.status.code(), Some(0), "{case} ares");
    let expected = without_generator(&fs::read(root.join("native/report/plate_1.gcode")).unwrap());
    let actual = without_generator(&fs::read(root.join("ares/report/plate_1.gcode")).unwrap());
    let mismatch = expected
        .iter()
        .zip(&actual)
        .position(|(a, b)| a != b)
        .or_else(|| (expected.len() != actual.len()).then_some(expected.len().min(actual.len())));
    assert_eq!(
        mismatch,
        None,
        "{case}: lengths {}/{}",
        expected.len(),
        actual.len()
    );
}

fn prepare_case(root: &Path, case: &str, input: &[u8]) -> PathBuf {
    let dir = root.join(case);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("model.stl"), input).unwrap();
    write_native_presets(&dir);
    for side in ["native", "ares"] {
        fs::create_dir_all(dir.join(side).join("report")).unwrap();
    }
    dir
}

fn run_side(runner: &OrcaRunner, root: &Path, side: &str, args: &[&str]) -> std::process::Output {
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

fn without_generator(gcode: &[u8]) -> Vec<u8> {
    let mut generator_lines = 0;
    let filtered = gcode
        .split_inclusive(|&byte| byte == b'\n')
        .filter(|line| {
            if line.starts_with(b"; generated by ") {
                generator_lines += 1;
                false
            } else {
                true
            }
        })
        .flatten()
        .copied()
        .collect();
    assert_eq!(generator_lines, 1);
    filtered
}

fn box_facets() -> Vec<Facet> {
    let mut vertices = [[0.0_f32; 3]; 8];
    for (slot, bits) in [
        [0, 0, 0],
        [1, 0, 0],
        [1, 1, 0],
        [0, 1, 0],
        [0, 0, 1],
        [1, 0, 1],
        [1, 1, 1],
        [0, 1, 1],
    ]
    .into_iter()
    .enumerate()
    {
        vertices[slot] = [
            bits[0] as f32 * 20.0,
            bits[1] as f32 * 20.0,
            bits[2] as f32 * 20.0,
        ];
    }
    const FACES: [[usize; 3]; 12] = [
        [0, 2, 3],
        [0, 3, 1],
        [4, 5, 7],
        [4, 7, 6],
        [0, 1, 5],
        [0, 5, 4],
        [2, 6, 7],
        [2, 7, 3],
        [0, 4, 6],
        [0, 6, 2],
        [1, 3, 7],
        [1, 7, 5],
    ];
    FACES.iter().map(|face| face.map(|i| vertices[i])).collect()
}

fn nan_facet() -> Facet {
    let nan = f32::NAN;
    [[nan, 1.0, 1.0], [5.0, 5.0, 5.0], [6.0, 7.0, 8.0]]
}

fn inf_facet() -> Facet {
    let inf = f32::INFINITY;
    [[inf, 1.0, 1.0], [5.0, 5.0, 5.0], [6.0, 7.0, 8.0]]
}

fn with_first(mut facets: Vec<Facet>, first: Facet) -> Vec<Facet> {
    facets.insert(0, first);
    facets
}

fn with_extra(mut facets: Vec<Facet>, extra: Facet) -> Vec<Facet> {
    facets.push(extra);
    facets
}

fn binary_stl(facets: &[Facet]) -> Vec<u8> {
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

fn ascii_stl(facets: &[Facet]) -> Vec<u8> {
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

fn overflow_ascii_stl() -> Vec<u8> {
    let facets = box_facets();
    let mut text = String::from("solid mesh\n");
    let mut replaced = false;
    for facet in &facets {
        text.push_str("facet normal 0 0 0\nouter loop\n");
        for point in facet {
            if !replaced && *point == [20.0, 20.0, 20.0] {
                text.push_str("vertex 1e39 20 20\n");
                replaced = true;
            } else {
                text.push_str(&format!(
                    "vertex {} {} {}\n",
                    token(point[0]),
                    token(point[1]),
                    token(point[2])
                ));
            }
        }
        text.push_str("endloop\nendfacet\n");
    }
    assert!(replaced);
    text.push_str("endsolid mesh\n");
    text.into_bytes()
}

fn token(value: f32) -> String {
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
