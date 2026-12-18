use std::{ffi::OsString, fs};

use super::{ares_bin, args, artifacts_dir, compare_members, presets, run_success};
use crate::OrcaRunner;

#[test]
fn cli_export_3mf_unsliced_stl_multiple_ground_options_follow_argv_order_like_native() {
    compare_transform_rows(&[
        (
            "two-ground-largest-normal",
            &["--ground-largest-face", "--ground-face-normal=1,0,0"],
        ),
        (
            "two-ground-normal-largest",
            &["--ground-face-normal=1,0,0", "--ground-largest-face"],
        ),
    ]);
}

#[test]
fn cli_export_3mf_unsliced_stl_rotate_and_ground_follow_argv_order_like_native() {
    compare_transform_rows(&[
        (
            "rotate-then-ground",
            &["--rotate-x", "30", "--ground-face-normal", "0,1,0"],
        ),
        (
            "ground-then-rotate",
            &["--ground-face-normal", "0,1,0", "--rotate-x", "30"],
        ),
    ]);
}

fn compare_transform_rows(rows: &[(&str, &[&str])]) {
    let Some(runner) = OrcaRunner::from_env().unwrap() else {
        return;
    };
    let root = artifacts_dir();
    let model = root.join("prism.stl");
    fs::write(&model, rectangular_prism_stl()).unwrap();
    let (settings, filament) = presets(&root);
    let native: Vec<_> = rows
        .iter()
        .map(|(label, extra)| {
            let argv: Vec<OsString> = args(
                None,
                Some("0"),
                Some((&settings, &filament)),
                extra,
                &[&model],
            );
            run_success(runner.bin(), &root, &format!("native-{label}"), &argv)
        })
        .collect();
    assert_ne!(
        member(&native[0].0, "3D/3dmodel.model"),
        member(&native[1].0, "3D/3dmodel.model"),
        "Native argv order did not change the exported geometry at {root:?}"
    );
    for ((label, extra), (members, report, stdout)) in rows.iter().zip(native) {
        let argv: Vec<OsString> = args(
            None,
            Some("0"),
            Some((&settings, &filament)),
            extra,
            &[&model],
        );
        let run_name = format!("ares-{label}");
        let (actual, ares_report, ares_stdout) = run_success(ares_bin(), &root, &run_name, &argv);
        compare_members(&members, &actual, &root.join(&run_name));
        assert_eq!(report, ares_report, "{root:?}");
        assert_eq!(stdout, ares_stdout, "{root:?}");
    }
}

fn member<'a>(members: &'a [(String, Vec<u8>)], name: &str) -> &'a [u8] {
    &members
        .iter()
        .find(|(part, _)| part == name)
        .unwrap_or_else(|| panic!("missing archive member {name}"))
        .1
}

fn rectangular_prism_stl() -> Vec<u8> {
    let vertices = [
        [0.0_f32, 0.0, 0.0],
        [20.0, 0.0, 0.0],
        [20.0, 20.0, 0.0],
        [0.0, 20.0, 0.0],
        [0.0, 0.0, 40.0],
        [20.0, 0.0, 40.0],
        [20.0, 20.0, 40.0],
        [0.0, 20.0, 40.0],
    ];
    let faces = [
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
    bytes.extend(12_u32.to_le_bytes());
    for face in faces {
        bytes.extend([0; 12]);
        for index in face {
            for coordinate in vertices[index] {
                bytes.extend(coordinate.to_le_bytes());
            }
        }
        bytes.extend([0; 2]);
    }
    bytes
}
