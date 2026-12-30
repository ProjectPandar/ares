use crate::runner::native_command::Command;
use std::{
    fs,
    path::{Path, PathBuf},
};

use super::write_native_presets;
use crate::OrcaRunner;

type Facet = [[f32; 3]; 3];

#[test]
fn import_repair_row1_open_shell_keeps_nearby_weld() {
    let mut facets = box_facets();
    facets.pop();
    shift(&mut facets, 4, 1, [0.0, 0.3, 0.0]);
    compare_export("row1-open-shell-nearby", &binary_stl(&facets), false);
}

#[test]
fn import_repair_row2_nearby_degenerate_collapses() {
    let mut facets = box_facets();
    shift(&mut facets, 4, 1, [0.004, 0.0, 0.0]);
    facets.pop();
    compare_export("row2-degenerate-collapse", &binary_stl(&facets), false);
}

#[test]
fn import_repair_row3_loose_facet_removed_from_open_shell() {
    let mut facets = box_facets();
    facets.pop();
    facets.push(loose_facet());
    compare_export("row3-open-loose", &binary_stl(&facets), false);
}

#[test]
fn import_repair_row4_grid_cell_overflow_matches_native() {
    let mut facets = box_facets();
    facets.pop();
    facets.push(sliver_facet());
    compare_export("row4-tiny-edge-overflow", &binary_stl(&facets), false);
}

#[test]
fn import_repair_row5_first_facet_tolerance_matches_native() {
    let first_gap = binary_stl(&with_first(box_facets(), repeated_facet(false)));
    compare_export("row5-first-gap", &first_gap, false);

    let mut shifted = box_facets();
    shift(&mut shifted, 4, 1, [0.3, 0.0, 0.0]);
    let shortens = binary_stl(&with_first(shifted, repeated_facet(true)));
    compare_export("row5-shortens", &shortens, false);

    let mut open = box_facets();
    open.pop();
    let tolerance_zero = binary_stl(&with_first(open, repeated_facet(false)));
    compare_export("row5-open-tolerance-zero", &tolerance_zero, false);
}

#[test]
fn import_repair_row6_repeated_corner_with_loose_open_matches_native() {
    let mut facets = box_facets();
    facets.pop();
    facets.push(repeated_facet(false));
    facets.push(loose_facet());
    compare_export("row6-degenerate-open-loose", &binary_stl(&facets), false);
}

#[test]
fn import_repair_row10_convert_unit_uses_its_volume() {
    for (case, dims, min) in [
        (
            "near8",
            [1.442_362, 2.773_229_1, 2.0],
            [0.0, 0.0, 18.725_805],
        ),
        (
            "near0008",
            [0.241_850_58, 0.165_391_37, 0.2],
            [0.0, 0.0, 0.0],
        ),
        (
            "near-rev",
            [0.157_897_7, 0.253_328_6, 0.2],
            [0.0, 0.035_244_24, 0.0],
        ),
    ] {
        let stl = binary_stl(&box_from_dims(dims, min));
        compare_export(&format!("row10-{case}"), &stl, true);
    }
}

#[test]
fn import_repair_closed_box_control_matches_native() {
    compare_export("control-closed-box", &binary_stl(&box_facets()), false);
}

#[test]
fn import_repair_sliced_open_weld_matches_native_gcode() {
    let mut facets = box_facets();
    shift(&mut facets, 4, 1, [0.0, 0.3, 0.0]);
    facets.pop();
    compare_slice("slice-open-weld", &binary_stl(&facets));
}

#[test]
fn import_repair_sliced_cracked_shell_matches_native_gcode() {
    compare_slice("slice-cracked-shell", &cracked_shell());
}

fn cracked_shell() -> Vec<u8> {
    let facets = grid_box();
    let mut jittered = Vec::new();
    for (facet_index, facet) in facets.iter().enumerate() {
        let mut out = [[0.0_f32; 3]; 3];
        for (corner, point) in facet.iter().enumerate() {
            for axis in 0..3 {
                let factor = ((facet_index * 17 + corner * 31 + axis * 13) % 7) as f32;
                out[corner][axis] = point[axis] + 0.1 * (factor - 3.0) / 3.0;
            }
        }
        jittered.push(out);
    }
    jittered.pop();
    binary_stl(&jittered)
}

fn grid_box() -> Vec<Facet> {
    let mut facets = Vec::new();
    for (axis, side) in (0..3).flat_map(|axis| [(axis, 0.0_f32), (axis, 20.0)]) {
        for i in 0..2 {
            for j in 0..2 {
                push_grid_facets(&mut facets, axis, side, i, j);
            }
        }
    }
    facets
}

fn push_grid_facets(facets: &mut Vec<Facet>, axis: usize, side: f32, i: i32, j: i32) {
    let point = |a: i32, b: i32| {
        let mut q = [0.0_f32; 3];
        q[axis] = side;
        q[(axis + 1) % 3] = a as f32 * 10.0;
        q[(axis + 2) % 3] = b as f32 * 10.0;
        q
    };
    let (a, b, c, d) = (
        point(i, j),
        point(i + 1, j),
        point(i + 1, j + 1),
        point(i, j + 1),
    );
    if side == 0.0 {
        facets.push([a, c, b]);
        facets.push([a, d, c]);
    } else {
        facets.push([a, b, c]);
        facets.push([a, c, d]);
    }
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
    run_sides(&runner, &root, &args);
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
    run_sides(&runner, &root, &["--arrange", "1", "--slice", "0"]);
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

fn run_sides(runner: &OrcaRunner, root: &Path, args: &[&str]) {
    for (side, bin) in [
        ("native", runner.bin().as_path()),
        ("ares", Path::new(env!("CARGO_BIN_EXE_ares"))),
    ] {
        let dir = root.join(side);
        let mut command = Command::new(bin);
        if side == "native" {
            command
                .arg("--logfile")
                .arg(root.join(format!("{side}.log")));
        }
        let output = command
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
            .unwrap();
        fs::write(dir.with_extension("stderr"), &output.stderr).unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "{side} {} failed: {}",
            root.display(),
            String::from_utf8_lossy(&output.stderr)
        );
    }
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
    box_from_dims([20.0; 3], [0.0; 3])
}

fn box_from_dims(dims: [f32; 3], min: [f32; 3]) -> Vec<Facet> {
    const ORDER: [(usize, usize, usize); 8] = [
        (0, 0, 0),
        (1, 0, 0),
        (1, 1, 0),
        (0, 1, 0),
        (0, 0, 1),
        (1, 0, 1),
        (1, 1, 1),
        (0, 1, 1),
    ];
    let mut vertices = [[0.0_f32; 3]; 8];
    for (slot, (x, y, z)) in ORDER.into_iter().enumerate() {
        vertices[slot] = [
            min[0] + dims[0] * x as f32,
            min[1] + dims[1] * y as f32,
            min[2] + dims[2] * z as f32,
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
    FACES
        .iter()
        .map(|face| face.map(|index| vertices[index]))
        .collect()
}

fn shift(facets: &mut [Facet], facet: usize, corner: usize, delta: [f32; 3]) {
    for axis in 0..3 {
        facets[facet][corner][axis] += delta[axis];
    }
}

fn loose_facet() -> Facet {
    [[50.0, 50.0, 5.0], [57.0, 50.0, 5.0], [50.0, 58.0, 9.0]]
}

fn sliver_facet() -> Facet {
    [[100.0, 0.0, 0.0], [100.0, 1e-8, 0.0], [100.0, 0.0, 10.0]]
}

fn repeated_facet(first_two_equal: bool) -> Facet {
    if first_two_equal {
        [[3.0, 3.0, 0.0], [3.0, 3.0, 0.0], [9.0, 9.0, 0.0]]
    } else {
        [[3.0, 3.0, 0.0], [3.01, 3.0, 0.0], [3.01, 3.0, 0.0]]
    }
}

fn with_first(mut facets: Vec<Facet>, first: Facet) -> Vec<Facet> {
    facets.insert(0, first);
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
